//! Core service logic for `rox.ext.linear` (D17).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::host::{ConnectionState, Host};
use super::{DiagnosticProblem, PackageError, ToolCall};

/// Fixed remote MCP connection slug declared in `rox-extension.json` `remoteMcp`.
pub const REMOTE_MCP_CONNECTION: &str = "linear";

/// Fixed official Linear MCP endpoint (non-configurable to prevent grant redirection).
pub const LINEAR_MCP_URL: &str = "https://mcp.linear.app/mcp";

/// Read-only tool allowlist matching `rox-extension.json` `remoteMcp[0].readTools`.
pub const REMOTE_MCP_READ_TOOLS: &[&str] = &["get_issue", "list_issues", "search_issues"];

/// Normalized Linear issue summary rendered by the chat card and usable in Chain 3 (`D15 -> D17 -> B19`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSummary {
    pub key: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Validate a Linear issue key such as `ENG-1` or `ROX-123`.
pub fn is_valid_issue_key(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some((prefix, number)) = trimmed.split_once('-') else {
        return false;
    };
    if prefix.is_empty() || prefix.len() > 10 || number.is_empty() || number.len() > 7 {
        return false;
    }
    let mut pbytes = prefix.bytes();
    let Some(first) = pbytes.next() else {
        return false;
    };
    let prefix_ok =
        first.is_ascii_uppercase() && pbytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let mut nbytes = number.bytes();
    let Some(nfirst) = nbytes.next() else {
        return false;
    };
    let num_ok = (b'1'..=b'9').contains(&nfirst) && nbytes.all(|b| b.is_ascii_digit());
    prefix_ok && num_ok
}

/// Check `remoteMcp` allowlist BEFORE any byte leaves the host (CONTRACT §20).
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

/// Enforce live per-call consent BEFORE any MCP request.
/// If consent was revoked for this profile/session, drops any warm session handle,
/// writes an audit denial, and fails immediately with `linear/consent-revoked`.
fn check_live_consent<H: Host>(host: &H, session_id: Option<&str>) -> Result<(), PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    if !host.check_consent(session_id) || !host.has_permission("connections.use") {
        if let Some(sid) = session_id {
            host.drop_session_handle(sid);
        }
        host.audit("deny", "linear/consent-revoked", session_id);
        return Err(PackageError::new(
            "linear/consent-revoked",
            "consent to Linear was revoked for this extension",
        ));
    }
    Ok(())
}

fn sanitize_https_url(raw: Option<&str>) -> Option<String> {
    let u = raw?.trim();
    if u.starts_with("https://") && !u.chars().any(char::is_whitespace) {
        Some(u.to_owned())
    } else {
        None
    }
}

fn configured_card_fields<H: Host>(host: &H) -> Vec<String> {
    match host.setting("issue-card-fields") {
        Some(Value::String(s)) => s
            .split(',')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(ToOwned::to_owned)
            .collect(),
        _ => vec!["state".to_owned(), "assignee".to_owned()],
    }
}

/// Find one Linear issue by key via `remoteMcp` allowlisted `get_issue`.
pub async fn find_issue<H: Host>(
    host: &H,
    raw_key: &str,
    session_id: Option<&str>,
) -> Result<IssueSummary, PackageError> {
    let key = raw_key.trim().to_ascii_uppercase();
    if !is_valid_issue_key(&key) {
        return Err(PackageError::new(
            "linear/invalid-key",
            "expected key such as ENG-123",
        ));
    }

    // Per-call consent check runs BEFORE any connection or MCP call.
    check_live_consent(host, session_id)?;

    match host.connection_state() {
        ConnectionState::Connected => {}
        ConnectionState::Disconnected => {
            return Err(PackageError::new(
                "linear/not-connected",
                "Linear is not connected",
            ));
        }
        ConnectionState::AdminApprovalRequired => {
            return Err(PackageError::new(
                "linear/admin-approval-required",
                "Linear workspace requires admin approval",
            ));
        }
        ConnectionState::Unavailable => {
            return Err(PackageError::new(
                "linear/upstream-unavailable",
                "Linear MCP server is unavailable",
            ));
        }
    }

    enforce_remote_mcp_read_allowlist("get_issue")?;

    let raw = host
        .remote_mcp_call(REMOTE_MCP_CONNECTION, "get_issue", json!({ "key": key }))
        .await?;

    if raw.get("notFound").and_then(Value::as_bool) == Some(true) || raw.is_null() {
        return Err(PackageError::new(
            "linear/issue-not-found",
            format!("issue {key} not found"),
        ));
    }

    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| PackageError::new("linear/issue-not-found", "missing issue title"))?
        .to_owned();
    let fields = configured_card_fields(host);
    let show = |name: &str| fields.iter().any(|f| f == name);

    let summary = IssueSummary {
        key: raw
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or(&key)
            .to_owned(),
        title,
        state: show("state")
            .then(|| {
                raw.get("state")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .flatten(),
        assignee: show("assignee")
            .then(|| {
                raw.get("assignee")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .flatten(),
        priority: show("priority")
            .then(|| {
                raw.get("priority")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .flatten(),
        labels: if show("labels") {
            raw.get("labels")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        },
        url: sanitize_https_url(raw.get("url").and_then(Value::as_str)),
    };

    host.audit("allow", "linear/find-issue", session_id);
    Ok(summary)
}

/// Guarded generic call helper demonstrating that any non-allowlisted remote MCP tool is blocked.
pub async fn call_remote_tool<H: Host>(
    host: &H,
    tool: &str,
    args: Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    check_live_consent(host, session_id)?;
    enforce_remote_mcp_read_allowlist(tool)?;
    host.remote_mcp_call(REMOTE_MCP_CONNECTION, tool, args)
        .await
}

/// Agent tool entrypoint (`find-issue`).
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    match call.contribution_id.as_str() {
        "find-issue" => {
            let key = call
                .input
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("linear/invalid-key", "missing key"))?;
            let issue = find_issue(host, key, call.session_id.as_deref()).await?;
            let mut text = format!("{}: {}", issue.key, issue.title);
            if let Some(state) = &issue.state {
                text.push_str(&format!(" [{state}]"));
            }
            if let Some(assignee) = &issue.assignee {
                text.push_str(&format!(" ({assignee})"));
            }
            if let Some(url) = &issue.url {
                text.push_str(&format!(" — {url}"));
            }
            Ok(json!({ "text": text, "data": issue }))
        }
        other => Err(PackageError::new(
            "not_found",
            format!("unknown tool {other}"),
        )),
    }
}

/// Diagnose health of `rox.ext.linear`.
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
        ConnectionState::AdminApprovalRequired => out.push(DiagnosticProblem {
            code: "admin_approval_required".to_owned(),
            message_key: "error_admin_approval_required".to_owned(),
        }),
        ConnectionState::Unavailable => out.push(DiagnosticProblem {
            code: "upstream_unavailable".to_owned(),
            message_key: "error_upstream_unavailable".to_owned(),
        }),
    }
    out
}

/// Delete extension-owned storage keys; core MCP OAuth grant remains managed by Integrations.
pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
    let keys = host.storage_list("", 1000).await?;
    let mut removed = 0usize;
    for key in keys {
        host.storage_delete(&key).await?;
        removed += 1;
    }
    Ok(removed)
}
