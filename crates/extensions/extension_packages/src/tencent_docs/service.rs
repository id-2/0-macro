//! Core service logic for `rox.connector.tencent-docs` (D29).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::host::{ConnectionState, Host};
use super::policy::{
    AccessMode, REMOTE_MCP_CONNECTION, ToolClass, classify_tool, enforce_tool_policy,
};
use super::{DiagnosticProblem, PackageError, ToolCall};

/// Table excerpt returned by `read-table` for chat card rendering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableExcerpt {
    pub doc_id: String,
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub access_mode: AccessMode,
}

fn current_access_mode<H: Host>(host: &H) -> AccessMode {
    let raw = host.setting("access-mode");
    AccessMode::parse(raw.as_ref().and_then(Value::as_str))
}

fn check_live_consent<H: Host>(
    host: &H,
    tool_name: &str,
    session_id: Option<&str>,
) -> Result<(), PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    if !host.check_consent(session_id) || !host.has_permission("connections.use") {
        if let Some(sid) = session_id {
            host.drop_session_handle(sid);
        }
        host.audit("policy_denied", "consent_revoked", tool_name, session_id);
        return Err(PackageError::new(
            "permission_revoked",
            "access to Tencent Docs was revoked",
        ));
    }
    Ok(())
}

fn check_connection<H: Host>(host: &H) -> Result<(), PackageError> {
    match host.connection_state() {
        ConnectionState::Connected => Ok(()),
        ConnectionState::Disconnected => Err(PackageError::new(
            "tencent-docs/not-connected",
            "Tencent Docs is not connected",
        )),
        ConnectionState::Unavailable => Err(PackageError::new(
            "tencent-docs/unavailable",
            "Tencent Docs MCP server is unavailable",
        )),
    }
}

/// Invoke ANY remote Tencent Docs MCP tool through the mandatory policy gate.
///
/// In `read-only` mode, any write or unknown tool fails BEFORE any API call,
/// records `policy_denied` in the audit sink, and sends 0 bytes to Tencent Docs.
pub async fn guarded_mcp_call<H: Host>(
    host: &H,
    remote_tool: &str,
    arguments: Value,
    from_user_click: bool,
    session_id: Option<&str>,
) -> Result<Value, PackageError> {
    check_live_consent(host, remote_tool, session_id)?;

    let mode = current_access_mode(host);
    if let Err(err) = enforce_tool_policy(mode, remote_tool, from_user_click) {
        host.audit("policy_denied", err.code, remote_tool, session_id);
        return Err(err);
    }

    check_connection(host)?;

    let result = host
        .remote_mcp_call(REMOTE_MCP_CONNECTION, remote_tool, arguments)
        .await?;
    host.audit("allow", "ok", remote_tool, session_id);
    Ok(result)
}

/// Read a Tencent Docs table (`sheet.get`) and normalize rows for the chat card.
pub async fn read_table<H: Host>(
    host: &H,
    doc_id: &str,
    range: Option<&str>,
    session_id: Option<&str>,
) -> Result<TableExcerpt, PackageError> {
    let doc_id = doc_id.trim();
    if doc_id.is_empty() || doc_id.len() > 128 {
        return Err(PackageError::new("invalid_input", "invalid docId"));
    }

    let args = match range {
        Some(r) if !r.trim().is_empty() => json!({ "docId": doc_id, "range": r.trim() }),
        _ => json!({ "docId": doc_id }),
    };

    let raw = guarded_mcp_call(host, "sheet.get", args, false, session_id).await?;
    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or(doc_id)
        .to_owned();
    let headers: Vec<String> = raw
        .get("headers")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|v| {
                    v.as_str()
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| v.to_string())
                })
                .collect()
        })
        .unwrap_or_default();
    let rows: Vec<Vec<String>> = raw
        .get("rows")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_array)
                .map(|row| {
                    row.iter()
                        .map(|v| {
                            v.as_str()
                                .map(ToOwned::to_owned)
                                .unwrap_or_else(|| v.to_string())
                        })
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(TableExcerpt {
        doc_id: doc_id.to_owned(),
        title,
        headers,
        rows,
        access_mode: current_access_mode(host),
    })
}

/// Sign out: deletes local OAuth grant from Rox's server record and clears extension cache.
pub async fn sign_out<H: Host>(host: &H) -> Result<(), PackageError> {
    host.delete_oauth_grant().await?;
    let _ = delete_data(host).await?;
    host.audit("allow", "sign_out", "account.sign_out", None);
    Ok(())
}

/// Agent tool entrypoint (`read-table`, `call-tool`).
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    match call.contribution_id.as_str() {
        "read-table" => {
            let doc_id = call
                .input
                .get("docId")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing docId"))?;
            let range = call.input.get("range").and_then(Value::as_str);
            let table = read_table(host, doc_id, range, call.session_id.as_deref()).await?;
            let mut text = format!("{} ({} rows)", table.title, table.rows.len());
            if !table.headers.is_empty() {
                text.push_str(&format!("\n| {} |", table.headers.join(" | ")));
            }
            for row in &table.rows {
                text.push_str(&format!("\n| {} |", row.join(" | ")));
            }
            Ok(json!({ "text": text, "data": table }))
        }
        "call-tool" => {
            let remote_tool = call
                .input
                .get("toolName")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing toolName"))?;
            let args = call
                .input
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            // Agent calls ALWAYS pass from_user_click = false.
            let res = guarded_mcp_call(host, remote_tool, args, false, call.session_id.as_deref())
                .await?;
            Ok(json!({ "text": res.to_string(), "data": res }))
        }
        other => Err(PackageError::new(
            "not_found",
            format!("unknown tool {other}"),
        )),
    }
}

/// Diagnose health and surface any remote `readOnlyHint` vs manifest allowlist mismatch
/// (diagnostics only — policy always trusts manifest allowlist).
pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
    let mut out = Vec::new();
    if !host.has_permission("connections.use") || !host.check_consent(None) {
        out.push(DiagnosticProblem {
            code: "consent_revoked".to_owned(),
            message_key: "error_auth_incomplete".to_owned(),
        });
        return out;
    }
    match host.connection_state() {
        ConnectionState::Connected => {
            let remote_tools = host.list_remote_tools_for_diagnostics().await;
            for tool in remote_tools {
                if tool.read_only_hint == Some(true) && classify_tool(&tool.name) != ToolClass::Read
                {
                    out.push(DiagnosticProblem {
                        code: "remote_annotation_mismatch".to_owned(),
                        message_key: "error_unknown_tool".to_owned(),
                    });
                }
            }
        }
        ConnectionState::Disconnected => out.push(DiagnosticProblem {
            code: "not_connected".to_owned(),
            message_key: "status_disconnected".to_owned(),
        }),
        ConnectionState::Unavailable => out.push(DiagnosticProblem {
            code: "unavailable".to_owned(),
            message_key: "error_unavailable".to_owned(),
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
