//! Core service logic for `rox.ext.notion` (D18).
//!
//! Enforces strict attached-page scoping and zero content caching:
//! - Only pages explicitly attached by the user (and accessible within the user's
//!   Notion OAuth grant) can be read.
//! - Out-of-scope pages fail with `notion/page-not-found` on attach and
//!   `notion/page-not-attached` on read (0 MCP calls on unattached read).
//! - Page/block body content is NEVER written to extension storage, cache, or search index.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::host::{ConnectionState, Host};
use super::{DiagnosticProblem, PackageError, ToolCall};

/// Fixed remote MCP connection slug declared in `rox-extension.json` `remoteMcp`.
pub const REMOTE_MCP_CONNECTION: &str = "notion";
/// Fixed official Notion MCP endpoint.
pub const NOTION_MCP_URL: &str = "https://mcp.notion.com/mcp";
/// Read-only allowlist matching `rox-extension.json` `remoteMcp[0].readTools`.
pub const REMOTE_MCP_READ_TOOLS: &[&str] = &["get_page", "get_block", "get_block_children"];
/// Storage key holding ONLY attached page metadata (ids + titles + timestamps; zero block content).
pub const ATTACHED_PAGES_KEY: &str = "attached/pages";
/// Default maximum bytes returned for one block read.
pub const DEFAULT_MAX_BLOCK_BYTES: usize = 65_536;

/// Metadata of one user-attached Notion page (never holds page body or block text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachedPage {
    pub page_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_edited_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub added_at_ms: i64,
}

/// Live block read result returned to the caller (never cached by the extension).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockExcerpt {
    pub page_id: String,
    pub page_title: String,
    pub block_id: String,
    pub block_type: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_edited_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

pub fn enforce_remote_mcp_read_allowlist(tool: &str) -> Result<(), PackageError> {
    if REMOTE_MCP_READ_TOOLS.contains(&tool) {
        Ok(())
    } else {
        Err(PackageError::new(
            "permission_denied",
            format!("tool {tool} is not in remoteMcp readTools allowlist"),
        ))
    }
}

fn check_live_consent<H: Host>(host: &H, session_id: Option<&str>) -> Result<(), PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    if !host.check_consent(session_id) || !host.has_permission("connections.use") {
        if let Some(sid) = session_id {
            host.drop_session_handle(sid);
        }
        host.audit("deny", "notion/consent-revoked", session_id);
        return Err(PackageError::new(
            "notion/consent-revoked",
            "access to Notion was revoked for this extension",
        ));
    }
    Ok(())
}

fn check_connection<H: Host>(host: &H) -> Result<(), PackageError> {
    match host.connection_state() {
        ConnectionState::Connected => Ok(()),
        ConnectionState::Disconnected => Err(PackageError::new(
            "notion/not-connected",
            "Notion is not connected",
        )),
        ConnectionState::Unavailable => Err(PackageError::new(
            "notion/upstream-unavailable",
            "Notion MCP server is unavailable",
        )),
    }
}

fn sanitize_https_url(raw: Option<&str>) -> Option<String> {
    let u = raw?.trim();
    if u.starts_with("https://") && !u.chars().any(char::is_whitespace) {
        Some(u.to_owned())
    } else {
        None
    }
}

fn max_block_bytes<H: Host>(host: &H) -> usize {
    host.setting("max-block-bytes")
        .and_then(|v| v.as_u64())
        .map(|n| (n as usize).clamp(1024, DEFAULT_MAX_BLOCK_BYTES))
        .unwrap_or(DEFAULT_MAX_BLOCK_BYTES)
}

/// Read the list of currently attached pages from extension storage.
pub async fn list_attached_pages<H: Host>(host: &H) -> Result<Vec<AttachedPage>, PackageError> {
    match host.storage_get(ATTACHED_PAGES_KEY).await? {
        Some(stored) => Ok(serde_json::from_value(stored.value).unwrap_or_default()),
        None => Ok(Vec::new()),
    }
}

/// Attach a Notion page if and only if the user's Notion grant can access it.
/// An out-of-scope page fails with `notion/page-not-found` and writes NOTHING.
pub async fn attach_page<H: Host>(
    host: &H,
    page_id: &str,
    session_id: Option<&str>,
) -> Result<AttachedPage, PackageError> {
    let page_id = page_id.trim();
    if page_id.is_empty() || page_id.len() > 128 {
        return Err(PackageError::new("invalid_input", "invalid pageId"));
    }
    check_live_consent(host, session_id)?;
    check_connection(host)?;
    enforce_remote_mcp_read_allowlist("get_page")?;

    let raw = host
        .remote_mcp_call(
            REMOTE_MCP_CONNECTION,
            "get_page",
            json!({ "pageId": page_id }),
        )
        .await?;

    if raw.get("notFound").and_then(Value::as_bool) == Some(true) || raw.is_null() {
        host.audit("deny", "notion/page-not-found", session_id);
        return Err(PackageError::new(
            "notion/page-not-found",
            "page not found or outside your Notion grant",
        ));
    }

    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| PackageError::new("notion/page-not-found", "missing page title"))?
        .to_owned();

    let entry = AttachedPage {
        page_id: page_id.to_owned(),
        title,
        last_edited_time: raw
            .get("lastEditedTime")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        url: sanitize_https_url(raw.get("url").and_then(Value::as_str)),
        added_at_ms: host.now_ms(),
    };

    let mut pages = list_attached_pages(host).await?;
    pages.retain(|p| p.page_id != entry.page_id);
    pages.push(entry.clone());
    let val = serde_json::to_value(&pages)
        .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
    host.storage_set(ATTACHED_PAGES_KEY, val, None).await?;
    host.audit("allow", "notion/attach-page", session_id);
    Ok(entry)
}

/// Detach a previously attached Notion page.
pub async fn detach_page<H: Host>(host: &H, page_id: &str) -> Result<bool, PackageError> {
    let mut pages = list_attached_pages(host).await?;
    let before = pages.len();
    pages.retain(|p| p.page_id != page_id);
    let removed = pages.len() != before;
    if removed {
        let val = serde_json::to_value(&pages)
            .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
        host.storage_set(ATTACHED_PAGES_KEY, val, None).await?;
    }
    Ok(removed)
}

/// Live-read one block from an ATTACHED Notion page.
/// Refuses unattached pages BEFORE any MCP request (`notion/page-not-attached`).
/// Never writes block text to storage, search index, or cache.
pub async fn read_block<H: Host>(
    host: &H,
    page_id: &str,
    block_id: &str,
    session_id: Option<&str>,
) -> Result<BlockExcerpt, PackageError> {
    let page_id = page_id.trim();
    let block_id = block_id.trim();
    if page_id.is_empty() || block_id.is_empty() {
        return Err(PackageError::new(
            "invalid_input",
            "pageId and blockId are required",
        ));
    }

    check_live_consent(host, session_id)?;
    check_connection(host)?;

    // Strictly require the page to be attached BEFORE touching the MCP server.
    let pages = list_attached_pages(host).await?;
    let Some(attached) = pages.into_iter().find(|p| p.page_id == page_id) else {
        host.audit("deny", "notion/page-not-attached", session_id);
        return Err(PackageError::new(
            "notion/page-not-attached",
            "attach the page before reading its blocks",
        ));
    };

    enforce_remote_mcp_read_allowlist("get_block")?;

    let raw = host
        .remote_mcp_call(
            REMOTE_MCP_CONNECTION,
            "get_block",
            json!({ "pageId": page_id, "blockId": block_id }),
        )
        .await?;

    if raw.get("notFound").and_then(Value::as_bool) == Some(true) || raw.is_null() {
        return Err(PackageError::new(
            "notion/page-not-found",
            "block not found or outside grant",
        ));
    }

    let text = raw
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let limit = max_block_bytes(host);
    if text.len() > limit {
        return Err(PackageError::new(
            "notion/block-too-large",
            format!("block exceeds limit of {limit} bytes"),
        ));
    }

    let block_type = raw
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("paragraph")
        .to_owned();

    host.audit("allow", "notion/read-block", session_id);

    Ok(BlockExcerpt {
        page_id: attached.page_id,
        page_title: attached.title,
        block_id: block_id.to_owned(),
        block_type,
        text,
        last_edited_time: attached.last_edited_time,
        url: attached.url,
    })
}

/// Agent tool entrypoint (`read-block`).
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    match call.contribution_id.as_str() {
        "read-block" => {
            let page_id = call
                .input
                .get("pageId")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing pageId"))?;
            let block_id = call
                .input
                .get("blockId")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing blockId"))?;
            let excerpt = read_block(host, page_id, block_id, call.session_id.as_deref()).await?;
            let plain = format!("{}: {}", excerpt.page_title, excerpt.text);
            Ok(json!({ "text": plain, "data": excerpt }))
        }
        other => Err(PackageError::new(
            "not_found",
            format!("unknown tool {other}"),
        )),
    }
}

pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
    let mut out = Vec::new();
    if !host.has_permission("connections.use") || !host.check_consent(None) {
        out.push(DiagnosticProblem {
            code: "consent_revoked".to_owned(),
            message_key: "error_consent_revoked".to_owned(),
        });
        return out;
    }
    match host.connection_state() {
        ConnectionState::Connected => {}
        ConnectionState::Disconnected => out.push(DiagnosticProblem {
            code: "not_connected".to_owned(),
            message_key: "error_not_connected".to_owned(),
        }),
        ConnectionState::Unavailable => out.push(DiagnosticProblem {
            code: "upstream_unavailable".to_owned(),
            message_key: "error_upstream_unavailable".to_owned(),
        }),
    }
    out
}

pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
    let keys = host.storage_list("", 1000).await?;
    let mut removed = 0usize;
    for key in keys {
        host.storage_delete(&key).await?;
        removed += 1;
    }
    Ok(removed)
}
