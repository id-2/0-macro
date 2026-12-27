//! Core service logic for `rox.ext.linear` (D17 + full 11-tool suite).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::host::{ConnectionState, Host};
use super::{DiagnosticProblem, PackageError, ToolCall};

/// Fixed remote MCP connection slug declared in `rox-extension.json` `remoteMcp`.
pub const REMOTE_MCP_CONNECTION: &str = "linear";

/// Fixed official Linear MCP endpoint (non-configurable to prevent grant redirection).
pub const LINEAR_MCP_URL: &str = "https://mcp.linear.app/mcp";

/// Read-only tool allowlist matching `rox-extension.json` `remoteMcp[0].readTools`.
pub const REMOTE_MCP_READ_TOOLS: &[&str] = &[
    "get_issue",
    "list_issues",
    "search_issues",
    "get_team_context",
    "list_projects",
    "get_cycle",
    "run_view",
];

/// Write tool allowlist matching `rox-extension.json` `remoteMcp[0].writeTools`.
pub const REMOTE_MCP_WRITE_TOOLS: &[&str] = &["create_comment", "update_issue"];

const MAX_THREAD_WORK_ENTRIES: usize = 50;
const MAX_COMMENT_CHARS: usize = 4000;
const MAX_SUMMARY_CHARS: usize = 1000;
const MAX_QUERY_CHARS: usize = 200;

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

fn is_valid_team_key(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 32
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_valid_identifier(raw: &str, max_len: usize) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty() && trimmed.len() <= max_len && !trimmed.chars().any(char::is_control)
}

/// Check `remoteMcp` read allowlist BEFORE any byte leaves the host (CONTRACT §20).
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

/// Check `remoteMcp` write allowlist BEFORE any byte leaves the host (CONTRACT §20).
pub fn enforce_remote_mcp_write_allowlist(tool: &str) -> Result<(), PackageError> {
    if REMOTE_MCP_WRITE_TOOLS.contains(&tool) {
        Ok(())
    } else {
        Err(PackageError::new(
            "permission_denied",
            format!("tool {tool} is not in remoteMcp writeTools allowlist"),
        ))
    }
}

/// Enforce live per-call consent BEFORE any MCP request or storage mutation.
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

fn check_connection_ready<H: Host>(host: &H) -> Result<(), PackageError> {
    match host.connection_state() {
        ConnectionState::Connected => Ok(()),
        ConnectionState::Disconnected => Err(PackageError::new(
            "linear/not-connected",
            "Linear is not connected",
        )),
        ConnectionState::AdminApprovalRequired => Err(PackageError::new(
            "linear/admin-approval-required",
            "Linear workspace requires admin approval",
        )),
        ConnectionState::Unavailable => Err(PackageError::new(
            "linear/upstream-unavailable",
            "Linear MCP server is unavailable",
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

fn summarize_issue(
    raw: &Value,
    fallback_key: Option<&str>,
    fields: &[String],
) -> Option<IssueSummary> {
    let show = |name: &str| fields.iter().any(|f| f == name);
    let key = raw
        .get("key")
        .or_else(|| raw.get("identifier"))
        .and_then(Value::as_str)
        .or(fallback_key)?
        .to_owned();
    let title = raw.get("title").and_then(Value::as_str)?.to_owned();
    Some(IssueSummary {
        key,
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
    })
}

fn sanitize_urls_in_value(value: Value) -> Value {
    match value {
        Value::Object(mut map) => {
            for (k, v) in map.iter_mut() {
                if k == "url" || k == "htmlUrl" || k == "webUrl" {
                    let clean = v.as_str().and_then(|s| sanitize_https_url(Some(s)));
                    *v = clean.map_or(Value::Null, Value::String);
                } else {
                    let taken = std::mem::replace(v, Value::Null);
                    *v = sanitize_urls_in_value(taken);
                }
            }
            Value::Object(map)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(sanitize_urls_in_value).collect()),
        other => other,
    }
}

fn bounded_limit(input: &Value, default_limit: u64, max_limit: u64) -> u64 {
    input
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(default_limit)
        .clamp(1, max_limit)
}

fn resolve_session_id<'a>(
    input: &'a Value,
    fallback: Option<&'a str>,
) -> Result<String, PackageError> {
    let raw = input
        .get("sessionId")
        .and_then(Value::as_str)
        .or(fallback)
        .map(str::trim)
        .unwrap_or("");
    if !is_valid_identifier(raw, 128) || raw.contains('/') {
        return Err(PackageError::new(
            "invalid_input",
            "valid sessionId is required",
        ));
    }
    Ok(raw.to_owned())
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
    check_connection_ready(host)?;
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

    let fields = configured_card_fields(host);
    let summary = summarize_issue(&raw, Some(&key), &fields)
        .ok_or_else(|| PackageError::new("linear/issue-not-found", "missing issue title"))?;

    host.audit("allow", "linear/find-issue", session_id);
    Ok(summary)
}

/// Guarded generic read helper demonstrating that any non-allowlisted remote MCP tool is blocked.
pub async fn call_remote_tool<H: Host>(
    host: &H,
    tool: &str,
    args: Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    check_live_consent(host, session_id)?;
    check_connection_ready(host)?;
    enforce_remote_mcp_read_allowlist(tool)?;
    let raw = host
        .remote_mcp_call(REMOTE_MCP_CONNECTION, tool, args)
        .await?;
    Ok(sanitize_urls_in_value(raw))
}

/// Guarded generic write helper allowing only declared `remoteMcp` writeTools.
pub async fn call_remote_write_tool<H: Host>(
    host: &H,
    tool: &str,
    args: Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    check_live_consent(host, session_id)?;
    check_connection_ready(host)?;
    enforce_remote_mcp_write_allowlist(tool)?;
    let raw = host
        .remote_mcp_call(REMOTE_MCP_CONNECTION, tool, args)
        .await?;
    Ok(sanitize_urls_in_value(raw))
}

async fn team_context<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let mut args = serde_json::Map::new();
    if let Some(team_key) = input.get("teamKey").and_then(Value::as_str) {
        let trimmed = team_key.trim().to_ascii_uppercase();
        if !is_valid_team_key(&trimmed) {
            return Err(PackageError::new("invalid_input", "invalid teamKey"));
        }
        args.insert("teamKey".to_owned(), Value::String(trimmed));
    }
    let raw = call_remote_tool(host, "get_team_context", Value::Object(args), session_id).await?;
    host.audit("allow", "linear/team-context", session_id);
    Ok(raw)
}

async fn search_issues<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let query = input
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
        return Err(PackageError::new(
            "invalid_input",
            "query must be 1 to 200 characters",
        ));
    }
    let mut args = json!({
        "query": query,
        "limit": bounded_limit(input, 25, 100),
    });
    if let Some(team_key) = input.get("teamKey").and_then(Value::as_str) {
        let trimmed = team_key.trim().to_ascii_uppercase();
        if !is_valid_team_key(&trimmed) {
            return Err(PackageError::new("invalid_input", "invalid teamKey"));
        }
        args["teamKey"] = Value::String(trimmed);
    }
    let raw = call_remote_tool(host, "search_issues", args, session_id).await?;
    let fields = configured_card_fields(host);
    let items: Vec<IssueSummary> = raw
        .get("issues")
        .and_then(Value::as_array)
        .or_else(|| raw.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| summarize_issue(item, None, &fields))
                .collect()
        })
        .unwrap_or_default();
    host.audit("allow", "linear/search-issues", session_id);
    Ok(json!({ "query": query, "count": items.len(), "issues": items }))
}

async fn list_issues<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let mut args = serde_json::Map::new();
    args.insert("limit".to_owned(), json!(bounded_limit(input, 25, 100)));
    if let Some(team_key) = input.get("teamKey").and_then(Value::as_str) {
        let trimmed = team_key.trim().to_ascii_uppercase();
        if !is_valid_team_key(&trimmed) {
            return Err(PackageError::new("invalid_input", "invalid teamKey"));
        }
        args.insert("teamKey".to_owned(), Value::String(trimmed));
    }
    for (field, max_len) in [("state", 80usize), ("assignee", 120), ("cycleId", 120)] {
        if let Some(val) = input.get(field).and_then(Value::as_str) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                if !is_valid_identifier(trimmed, max_len) {
                    return Err(PackageError::new(
                        "invalid_input",
                        format!("invalid {field}"),
                    ));
                }
                args.insert(field.to_owned(), Value::String(trimmed.to_owned()));
            }
        }
    }
    let raw = call_remote_tool(host, "list_issues", Value::Object(args), session_id).await?;
    let fields = configured_card_fields(host);
    let items: Vec<IssueSummary> = raw
        .get("issues")
        .and_then(Value::as_array)
        .or_else(|| raw.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| summarize_issue(item, None, &fields))
                .collect()
        })
        .unwrap_or_default();
    host.audit("allow", "linear/list-issues", session_id);
    Ok(json!({ "count": items.len(), "issues": items }))
}

async fn list_projects<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let mut args = serde_json::Map::new();
    args.insert("limit".to_owned(), json!(bounded_limit(input, 25, 100)));
    if let Some(team_key) = input.get("teamKey").and_then(Value::as_str) {
        let trimmed = team_key.trim().to_ascii_uppercase();
        if !is_valid_team_key(&trimmed) {
            return Err(PackageError::new("invalid_input", "invalid teamKey"));
        }
        args.insert("teamKey".to_owned(), Value::String(trimmed));
    }
    let raw = call_remote_tool(host, "list_projects", Value::Object(args), session_id).await?;
    host.audit("allow", "linear/list-projects", session_id);
    Ok(raw)
}

async fn get_cycle<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let cycle_id = input
        .get("cycleId")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if !is_valid_identifier(cycle_id, 120) {
        return Err(PackageError::new("invalid_input", "cycleId is required"));
    }
    let mut args = json!({ "cycleId": cycle_id });
    if let Some(include_issues) = input.get("includeIssues").and_then(Value::as_bool) {
        args["includeIssues"] = Value::Bool(include_issues);
    }
    let raw = call_remote_tool(host, "get_cycle", args, session_id).await?;
    host.audit("allow", "linear/get-cycle", session_id);
    Ok(raw)
}

async fn run_view<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let view_id = input
        .get("viewId")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if !is_valid_identifier(view_id, 120) {
        return Err(PackageError::new("invalid_input", "viewId is required"));
    }
    let args = json!({
        "viewId": view_id,
        "limit": bounded_limit(input, 50, 100),
    });
    let raw = call_remote_tool(host, "run_view", args, session_id).await?;
    host.audit("allow", "linear/run-view", session_id);
    Ok(raw)
}

async fn comment_issue<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let raw_key = input
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| PackageError::new("linear/invalid-key", "missing key"))?;
    let key = raw_key.trim().to_ascii_uppercase();
    if !is_valid_issue_key(&key) {
        return Err(PackageError::new(
            "linear/invalid-key",
            "expected key such as ENG-123",
        ));
    }
    let body = input
        .get("body")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if body.is_empty() || body.chars().count() > MAX_COMMENT_CHARS {
        return Err(PackageError::new(
            "invalid_input",
            "comment body must be 1 to 4000 characters",
        ));
    }
    let raw = call_remote_write_tool(
        host,
        "create_comment",
        json!({ "key": key, "body": body }),
        session_id,
    )
    .await?;
    host.audit("allow", "linear/comment-issue", session_id);
    Ok(raw)
}

async fn update_issue<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let raw_key = input
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| PackageError::new("linear/invalid-key", "missing key"))?;
    let key = raw_key.trim().to_ascii_uppercase();
    if !is_valid_issue_key(&key) {
        return Err(PackageError::new(
            "linear/invalid-key",
            "expected key such as ENG-123",
        ));
    }
    let mut args = serde_json::Map::new();
    args.insert("key".to_owned(), Value::String(key.clone()));
    let mut changed = false;

    if let Some(state) = input.get("state").and_then(Value::as_str) {
        let trimmed = state.trim();
        if !is_valid_identifier(trimmed, 80) {
            return Err(PackageError::new("invalid_input", "invalid state"));
        }
        args.insert("state".to_owned(), Value::String(trimmed.to_owned()));
        changed = true;
    }
    if let Some(assignee) = input.get("assignee").and_then(Value::as_str) {
        let trimmed = assignee.trim();
        if !is_valid_identifier(trimmed, 120) {
            return Err(PackageError::new("invalid_input", "invalid assignee"));
        }
        args.insert("assignee".to_owned(), Value::String(trimmed.to_owned()));
        changed = true;
    }
    if !changed {
        return Err(PackageError::new(
            "invalid_input",
            "at least one of state or assignee is required",
        ));
    }

    let raw = call_remote_write_tool(host, "update_issue", Value::Object(args), session_id).await?;
    host.audit("allow", "linear/update-issue", session_id);
    Ok(raw)
}

async fn bind_thread<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let raw_key = input
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| PackageError::new("linear/invalid-key", "missing key"))?;
    let key = raw_key.trim().to_ascii_uppercase();
    if !is_valid_issue_key(&key) {
        return Err(PackageError::new(
            "linear/invalid-key",
            "expected key such as ENG-123",
        ));
    }
    let resolved_session = resolve_session_id(input, session_id)?;
    check_live_consent(host, Some(&resolved_session))?;

    let storage_key = format!("thread-binding/{resolved_session}");
    let record = json!({
        "sessionId": resolved_session,
        "issueKey": key,
        "boundAtMs": host.now_ms(),
    });
    let revision = host.storage_set(&storage_key, record.clone(), None).await?;
    host.audit("allow", "linear/bind-thread", Some(&resolved_session));
    Ok(json!({ "binding": record, "revision": revision }))
}

async fn record_thread_work<H: Host>(
    host: &H,
    input: &Value,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    let resolved_session = resolve_session_id(input, session_id)?;
    let summary = input
        .get("summary")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if summary.is_empty() || summary.chars().count() > MAX_SUMMARY_CHARS {
        return Err(PackageError::new(
            "invalid_input",
            "summary must be 1 to 1000 characters",
        ));
    }
    let status = input
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("note");
    if !matches!(
        status,
        "started" | "in_progress" | "blocked" | "completed" | "note"
    ) {
        return Err(PackageError::new("invalid_input", "invalid work status"));
    }
    let issue_key = match input.get("key").and_then(Value::as_str) {
        Some(raw) if !raw.trim().is_empty() => {
            let norm = raw.trim().to_ascii_uppercase();
            if !is_valid_issue_key(&norm) {
                return Err(PackageError::new(
                    "linear/invalid-key",
                    "expected key such as ENG-123",
                ));
            }
            Some(norm)
        }
        _ => None,
    };

    check_live_consent(host, Some(&resolved_session))?;

    let storage_key = format!("thread-work/{resolved_session}");
    let existing = host.storage_get(&storage_key).await?;
    let mut entries = existing
        .as_ref()
        .and_then(|s| s.value.as_array())
        .cloned()
        .unwrap_or_default();
    let entry = json!({
        "sessionId": resolved_session,
        "issueKey": issue_key,
        "status": status,
        "summary": summary,
        "recordedAtMs": host.now_ms(),
    });
    entries.push(entry.clone());
    if entries.len() > MAX_THREAD_WORK_ENTRIES {
        let excess = entries.len() - MAX_THREAD_WORK_ENTRIES;
        entries.drain(0..excess);
    }
    let revision = host
        .storage_set(
            &storage_key,
            Value::Array(entries.clone()),
            existing.map(|s| s.revision),
        )
        .await?;
    host.audit(
        "allow",
        "linear/record-thread-work",
        Some(&resolved_session),
    );
    Ok(json!({
        "entry": entry,
        "count": entries.len(),
        "revision": revision,
    }))
}

/// Agent tool entrypoint covering all 11 Linear tools.
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let sid = call.session_id.as_deref();
    match call.contribution_id.as_str() {
        "find-issue" => {
            let key = call
                .input
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("linear/invalid-key", "missing key"))?;
            let issue = find_issue(host, key, sid).await?;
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
        "team-context" => team_context(host, &call.input, sid).await,
        "search-issues" => search_issues(host, &call.input, sid).await,
        "list-issues" => list_issues(host, &call.input, sid).await,
        "list-projects" => list_projects(host, &call.input, sid).await,
        "get-cycle" => get_cycle(host, &call.input, sid).await,
        "run-view" => run_view(host, &call.input, sid).await,
        "comment-issue" => comment_issue(host, &call.input, sid).await,
        "update-issue" => update_issue(host, &call.input, sid).await,
        "bind-thread" => bind_thread(host, &call.input, sid).await,
        "record-thread-work" => record_thread_work(host, &call.input, sid).await,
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
