//! Core service logic for `rox.connections.manager` (D15).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::form::{DraftProblem, ServerDraft, check_url_allowed, validate_draft};
use super::host::{ConnectedAppRow, Host, McpServerRow, ProbedTool};
use super::{DiagnosticProblem, PackageError, ToolCall};

/// Cached last probe result for a server (stored in extension storage under `probe/<name>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRecord {
    pub server_name: String,
    pub ok: bool,
    pub tool_count: usize,
    pub tools: Vec<ProbedTool>,
    pub error: Option<String>,
    pub checked_at_ms: i64,
}

/// Unified list returned by the Connections manager.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedConnections {
    pub apps: Vec<ConnectedAppRow>,
    pub servers: Vec<ServerWithProbe>,
}

/// One MCP server row joined with its last probe status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerWithProbe {
    pub server: McpServerRow,
    pub probe: Option<ProbeRecord>,
}

/// Parse `allowedHosts` setting (string array or comma-separated string).
pub fn allowed_hosts_from_host<H: Host>(host: &H) -> Vec<String> {
    match host.setting("allowed-hosts") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
        Some(Value::String(s)) => s
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(ToOwned::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn require_manage<H: Host>(host: &H) -> Result<(), PackageError> {
    if host.aborted() {
        return Err(PackageError::new("deactivated", "extension is inactive"));
    }
    if !host.has_permission("connections.manage") {
        return Err(PackageError::new(
            "permission_denied",
            "connections.manage is not granted",
        ));
    }
    Ok(())
}

/// Add or update an MCP server after validating draft rules, address guard,
/// and organization `allowed-hosts`. Never makes an outbound request on refusal.
pub async fn save_server<H: Host>(
    host: &H,
    draft: &ServerDraft,
    enabled: bool,
    expected_revision: Option<u64>,
) -> Result<McpServerRow, PackageError> {
    require_manage(host)?;
    let existing = host.list_mcp_servers().await?;
    let taken: Vec<String> = existing
        .iter()
        .filter(|row| {
            // Allow editing an existing server of the same name when expected_revision is set.
            expected_revision.is_none() || row.server_name != draft.name
        })
        .map(|row| row.server_name.clone())
        .collect();
    let allowed = allowed_hosts_from_host(host);
    let problems = validate_draft(draft, &taken, &allowed, host.address_policy());
    if let Some(first) = problems.first() {
        let code = match first {
            DraftProblem::HostNotAllowed => "connections/host-not-allowed",
            DraftProblem::NameTaken => "connections/name-taken",
            DraftProblem::StdioUnsupported => "connections/stdio-unsupported",
            _ => "invalid_input",
        };
        return Err(PackageError::new(
            code,
            format!("draft rejected: {first:?}"),
        ));
    }

    let current = existing.iter().find(|r| r.server_name == draft.name);
    let row = McpServerRow {
        server_name: draft.name.clone(),
        url: draft.url.trim().to_owned(),
        auth: draft.auth,
        enabled,
        authenticated: current.is_some_and(|c| c.authenticated)
            || draft.auth == super::form::AuthKind::None,
        has_oauth_grant: current.is_some_and(|c| c.has_oauth_grant),
        revision: current.map_or(0, |c| c.revision),
    };
    host.save_mcp_server(row, expected_revision).await
}

/// Probe a saved MCP server, cache its discovered tool list, and return the probe record.
pub async fn probe_server<H: Host>(
    host: &H,
    server_name: &str,
) -> Result<ProbeRecord, PackageError> {
    require_manage(host)?;
    let servers = host.list_mcp_servers().await?;
    let Some(server) = servers.into_iter().find(|s| s.server_name == server_name) else {
        return Err(PackageError::new(
            "not_found",
            format!("server {server_name} not found"),
        ));
    };

    let allowed = allowed_hosts_from_host(host);
    if check_url_allowed(&server.url, &allowed, host.address_policy()).is_err() {
        return Err(PackageError::new(
            "connections/host-not-allowed",
            "server URL violates host allowlist",
        ));
    }

    let record = match host.probe_mcp_server(&server.url).await {
        Ok(tools) => ProbeRecord {
            server_name: server.server_name.clone(),
            ok: true,
            tool_count: tools.len(),
            tools,
            error: None,
            checked_at_ms: host.now_ms(),
        },
        Err(err) => ProbeRecord {
            server_name: server.server_name.clone(),
            ok: false,
            tool_count: 0,
            tools: Vec::new(),
            error: Some(err.detail),
            checked_at_ms: host.now_ms(),
        },
    };
    let key = format!("probe/{}", server.server_name);
    let value = serde_json::to_value(&record)
        .map_err(|e| PackageError::new("invalid_input", e.to_string()))?;
    host.storage_set(&key, value, None).await?;
    Ok(record)
}

/// Enable or disable a saved server. Disabling removes its tools from available actions.
pub async fn set_server_enabled<H: Host>(
    host: &H,
    server_name: &str,
    enabled: bool,
) -> Result<McpServerRow, PackageError> {
    require_manage(host)?;
    host.set_mcp_server_enabled(server_name, enabled).await
}

/// Remove a saved server and its OAuth grant, plus clear cached probe data.
pub async fn remove_server<H: Host>(host: &H, server_name: &str) -> Result<(), PackageError> {
    require_manage(host)?;
    host.remove_mcp_server(server_name).await?;
    host.storage_delete(&format!("probe/{server_name}")).await?;
    Ok(())
}

/// Return all tools currently available to the agent from ENABLED MCP servers only.
pub async fn list_available_tools<H: Host>(
    host: &H,
) -> Result<Vec<(String, ProbedTool)>, PackageError> {
    require_manage(host)?;
    let servers = host.list_mcp_servers().await?;
    let mut available = Vec::new();
    for server in servers {
        if !server.enabled {
            continue;
        }
        let key = format!("probe/{}", server.server_name);
        if let Some(stored) = host.storage_get(&key).await?
            && let Ok(probe) = serde_json::from_value::<ProbeRecord>(stored.value)
            && probe.ok
        {
            for tool in probe.tools {
                available.push((server.server_name.clone(), tool));
            }
        }
    }
    Ok(available)
}

/// Invoke a tool on a managed MCP server, refusing immediately if disabled or disallowed.
pub async fn invoke_managed_tool<H: Host>(
    host: &H,
    server_name: &str,
    tool_name: &str,
    arguments: Value,
) -> Result<Value, PackageError> {
    require_manage(host)?;
    let servers = host.list_mcp_servers().await?;
    let Some(server) = servers.into_iter().find(|s| s.server_name == server_name) else {
        return Err(PackageError::new(
            "not_found",
            format!("server {server_name} not found"),
        ));
    };
    if !server.enabled {
        return Err(PackageError::new(
            "connections/disabled",
            format!("server {server_name} is disabled"),
        ));
    }
    let allowed = allowed_hosts_from_host(host);
    if check_url_allowed(&server.url, &allowed, host.address_policy()).is_err() {
        return Err(PackageError::new(
            "connections/host-not-allowed",
            "server URL violates host allowlist",
        ));
    }
    host.call_mcp_tool(server_name, tool_name, arguments).await
}

/// Build the unified Connections list (connected apps + custom MCP servers with probe state).
pub async fn list_unified<H: Host>(host: &H) -> Result<UnifiedConnections, PackageError> {
    require_manage(host)?;
    let apps = host.list_connected_apps().await?;
    let servers = host.list_mcp_servers().await?;
    let mut joined = Vec::with_capacity(servers.len());
    for server in servers {
        let probe = match host
            .storage_get(&format!("probe/{}", server.server_name))
            .await?
        {
            Some(stored) => serde_json::from_value::<ProbeRecord>(stored.value).ok(),
            None => None,
        };
        joined.push(ServerWithProbe { server, probe });
    }
    Ok(UnifiedConnections {
        apps,
        servers: joined,
    })
}

/// Agent tool entrypoint (`probe-server`, `invoke-tool`).
pub async fn dispatch_tool<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    match call.contribution_id.as_str() {
        "probe-server" => {
            let server_name = call
                .input
                .get("serverName")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::invalid("missing serverName"))?;
            let probe = probe_server(host, server_name).await?;
            let text = if probe.ok {
                format!(
                    "Connected to {}. Tools: {}",
                    probe.server_name, probe.tool_count
                )
            } else {
                format!(
                    "Could not connect to {}: {}",
                    probe.server_name,
                    probe.error.as_deref().unwrap_or("unknown")
                )
            };
            Ok(json!({ "text": text, "data": probe }))
        }
        "invoke-tool" => {
            let server_name = call
                .input
                .get("serverName")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::invalid("missing serverName"))?;
            let tool_name = call
                .input
                .get("toolName")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::invalid("missing toolName"))?;
            let args = call
                .input
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let res = invoke_managed_tool(host, server_name, tool_name, args).await?;
            Ok(json!({
                "text": res.to_string(),
                "data": { "serverName": server_name, "toolName": tool_name, "result": res }
            }))
        }
        other => Err(PackageError::new(
            "not_found",
            format!("unknown tool {other}"),
        )),
    }
}

/// Diagnose health of `rox.connections.manager`.
pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
    let mut out = Vec::new();
    if !host.has_permission("connections.manage") {
        out.push(DiagnosticProblem {
            code: "missing_permission".to_owned(),
            message_key: "diag_missing_permission".to_owned(),
        });
        return out;
    }
    if let Ok(servers) = host.list_mcp_servers().await {
        let allowed = allowed_hosts_from_host(host);
        for server in servers {
            if server.enabled
                && check_url_allowed(&server.url, &allowed, host.address_policy()).is_err()
            {
                out.push(DiagnosticProblem {
                    code: "host_not_allowed".to_owned(),
                    message_key: "error_host_not_allowed".to_owned(),
                });
            }
        }
    }
    out
}

/// Delete all extension-owned storage keys (`probe/*`, `ui/*`).
/// Preserves core `mcp_servers` rows owned by Settings -> MCP server.
pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
    let keys = host.storage_list("", 1000).await?;
    let mut removed = 0usize;
    for key in keys {
        host.storage_delete(&key).await?;
        removed += 1;
    }
    Ok(removed)
}
