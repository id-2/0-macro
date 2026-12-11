//! Integration and unit tests for D15 `rox.connections.manager`.
//!
//! Uses the real loopback Streamable-HTTP MCP contract test server
//! (`crate::mcp_contract_server::LocalMcpServer`).

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use crate::mcp_contract_server::{ContractToolResponse, LocalMcpHttpClient, LocalMcpServer};

use super::form::{
    AddressPolicy, AuthKind, DraftHeader, DraftProblem, ServerDraft, TransportKind, validate_draft,
};
use super::host::{ConnectedAppRow, Host, McpServerRow, ProbedTool, Stored};
use super::service;
use super::{ConnectionsManager, PackageError, ToolCall};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

struct FakeState {
    aborted: bool,
    policy: AddressPolicy,
    granted: HashSet<String>,
    settings: BTreeMap<String, Value>,
    storage: BTreeMap<String, (Value, u64)>,
    servers: BTreeMap<String, McpServerRow>,
    apps: Vec<ConnectedAppRow>,
    outbound_probes: usize,
    outbound_calls: usize,
}

struct FakeHost(Mutex<FakeState>);

impl FakeHost {
    fn new(policy: AddressPolicy) -> Self {
        Self(Mutex::new(FakeState {
            aborted: false,
            policy,
            granted: ["connections.manage", "connections.use", "network.connect"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            settings: BTreeMap::new(),
            storage: BTreeMap::new(),
            servers: BTreeMap::new(),
            apps: vec![ConnectedAppRow {
                slug: "pipedream-slack".to_owned(),
                display_name: "Slack".to_owned(),
                connected: true,
            }],
            outbound_probes: 0,
            outbound_calls: 0,
        }))
    }

    fn set_setting(&self, key: &str, value: Value) {
        self.0
            .lock()
            .expect("lock")
            .settings
            .insert(key.to_owned(), value);
    }

    fn set_aborted(&self, aborted: bool) {
        self.0.lock().expect("lock").aborted = aborted;
    }

    fn revoke(&self, cap: &str) {
        self.0.lock().expect("lock").granted.remove(cap);
    }

    fn outbound_count(&self) -> usize {
        let g = self.0.lock().expect("lock");
        g.outbound_probes + g.outbound_calls
    }

    fn server_count(&self) -> usize {
        self.0.lock().expect("lock").servers.len()
    }

    fn storage_len(&self) -> usize {
        self.0.lock().expect("lock").storage.len()
    }
}

impl Host for FakeHost {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }

    fn setting(&self, key: &str) -> Option<Value> {
        self.0.lock().expect("lock").settings.get(key).cloned()
    }

    fn aborted(&self) -> bool {
        self.0.lock().expect("lock").aborted
    }

    fn address_policy(&self) -> AddressPolicy {
        self.0.lock().expect("lock").policy
    }

    fn has_permission(&self, capability: &str) -> bool {
        self.0.lock().expect("lock").granted.contains(capability)
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .storage
            .get(key)
            .map(|(value, revision)| Stored {
                value: value.clone(),
                revision: *revision,
            }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut g = self.0.lock().expect("lock");
        let current = g.storage.get(key).map_or(0, |(_, rev)| *rev);
        if let Some(expected) = if_revision
            && current != expected
        {
            return Err(PackageError::new("invalid_input", "revision mismatch"));
        }
        let next = current + 1;
        g.storage.insert(key.to_owned(), (value, next));
        Ok(next)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.0.lock().expect("lock").storage.remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: u32) -> Result<Vec<String>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit as usize)
            .cloned()
            .collect())
    }

    async fn list_mcp_servers(&self) -> Result<Vec<McpServerRow>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .servers
            .values()
            .cloned()
            .collect())
    }

    async fn list_connected_apps(&self) -> Result<Vec<ConnectedAppRow>, PackageError> {
        Ok(self.0.lock().expect("lock").apps.clone())
    }

    async fn save_mcp_server(
        &self,
        mut row: McpServerRow,
        expected_revision: Option<u64>,
    ) -> Result<McpServerRow, PackageError> {
        let mut g = self.0.lock().expect("lock");
        if let Some(expected) = expected_revision {
            let actual = g.servers.get(&row.server_name).map_or(0, |r| r.revision);
            if actual != expected {
                return Err(PackageError::new(
                    "connections/conflict",
                    "stale server revision",
                ));
            }
        }
        row.revision += 1;
        g.servers.insert(row.server_name.clone(), row.clone());
        Ok(row)
    }

    async fn set_mcp_server_enabled(
        &self,
        server_name: &str,
        enabled: bool,
    ) -> Result<McpServerRow, PackageError> {
        let mut g = self.0.lock().expect("lock");
        let Some(row) = g.servers.get_mut(server_name) else {
            return Err(PackageError::new("not_found", "server not found"));
        };
        row.enabled = enabled;
        row.revision += 1;
        Ok(row.clone())
    }

    async fn remove_mcp_server(&self, server_name: &str) -> Result<(), PackageError> {
        let mut g = self.0.lock().expect("lock");
        g.servers.remove(server_name);
        Ok(())
    }

    async fn probe_mcp_server(&self, url: &str) -> Result<Vec<ProbedTool>, PackageError> {
        self.0.lock().expect("lock").outbound_probes += 1;
        let client = LocalMcpHttpClient::new(url, None);
        let defs = client
            .probe_tools()
            .map_err(|e| PackageError::new("host_unavailable", e))?;
        Ok(defs
            .into_iter()
            .map(|d| ProbedTool {
                name: d.name,
                description: d.description,
                read_only_hint: d.read_only_hint,
            })
            .collect())
    }

    async fn call_mcp_tool(
        &self,
        server_name: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Result<Value, PackageError> {
        let url = {
            let mut g = self.0.lock().expect("lock");
            g.outbound_calls += 1;
            g.servers
                .get(server_name)
                .map(|r| r.url.clone())
                .ok_or_else(|| PackageError::new("not_found", "server missing"))?
        };
        let client = LocalMcpHttpClient::new(url, None);
        let outcome = client
            .call_tool(tool_name, arguments)
            .map_err(|e| PackageError::new("host_unavailable", e))?;
        if outcome.is_error {
            return Err(PackageError::new(
                "host_unavailable",
                outcome.structured.to_string(),
            ));
        }
        Ok(outcome.structured)
    }
}

#[test]
fn acceptance_success_add_probe_invoke_and_disable_hides_tool() {
    let mcp = LocalMcpServer::builder("test-echo")
        .tool("echo", "Echo back payload", Some(true), |args| {
            ContractToolResponse::ok(json!({ "echoed": args["message"] }))
        })
        .start();

    let host = FakeHost::new(AddressPolicy::LocalTest);
    host.set_setting("allowed-hosts", json!(["127.0.0.1"]));

    let draft = ServerDraft {
        name: "test-echo".to_owned(),
        transport: TransportKind::StreamableHttp,
        url: mcp.url(),
        auth: AuthKind::None,
        ..ServerDraft::default()
    };

    let saved = block_on(service::save_server(&host, &draft, true, None)).expect("save");
    assert!(saved.enabled);

    // Probe via agent tool reports 1 tool (`echo`).
    let probe_res = block_on(ConnectionsManager::call_tool(
        &host,
        ToolCall {
            contribution_id: "probe-server".to_owned(),
            call_id: "c1".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({ "serverName": "test-echo" }),
        },
    ))
    .expect("probe");
    assert_eq!(probe_res["data"]["toolCount"], json!(1));
    assert_eq!(probe_res["data"]["tools"][0]["name"], json!("echo"));

    // Available tool list contains `echo`.
    let tools_before = block_on(service::list_available_tools(&host)).expect("list tools");
    assert_eq!(tools_before.len(), 1);
    assert_eq!(tools_before[0].1.name, "echo");

    // Invoke `echo` through managed tool dispatch -> real HTTP call to LocalMcpServer.
    let call_res = block_on(ConnectionsManager::call_tool(
        &host,
        ToolCall {
            contribution_id: "invoke-tool".to_owned(),
            call_id: "c2".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({
                "serverName": "test-echo",
                "toolName": "echo",
                "arguments": { "message": "hello-rox" }
            }),
        },
    ))
    .expect("invoke echo");
    assert_eq!(call_res["data"]["result"]["echoed"], json!("hello-rox"));
    assert_eq!(mcp.tool_calls_for("echo"), 1);

    // Disable the server -> `echo` immediately disappears from available actions & direct call refused.
    let disabled =
        block_on(service::set_server_enabled(&host, "test-echo", false)).expect("disable");
    assert!(!disabled.enabled);

    let tools_after = block_on(service::list_available_tools(&host)).expect("list after disable");
    assert!(tools_after.is_empty());

    let refused = block_on(service::invoke_managed_tool(
        &host,
        "test-echo",
        "echo",
        json!({ "message": "should-not-run" }),
    ))
    .expect_err("disabled server must refuse invoke");
    assert_eq!(refused.code, "connections/disabled");
    assert_eq!(mcp.tool_calls_for("echo"), 1);
}

#[test]
fn negative_disallowed_host_ip_literal_and_form_validation_make_zero_requests() {
    let host = FakeHost::new(AddressPolicy::Production);
    host.set_setting("allowed-hosts", json!(["mcp.linear.app", "*.example.com"]));

    // Host outside allowedHosts.
    let disallowed = ServerDraft {
        name: "evil".to_owned(),
        url: "https://untrusted.invalid/mcp".to_owned(),
        ..ServerDraft::default()
    };
    let err = block_on(service::save_server(&host, &disallowed, true, None))
        .expect_err("disallowed host");
    assert_eq!(err.code, "connections/host-not-allowed");
    assert_eq!(host.server_count(), 0);
    assert_eq!(host.outbound_count(), 0);

    // IP literal (SSRF metadata endpoint) rejected before any outbound request.
    let ip_literal = ServerDraft {
        name: "ssrf".to_owned(),
        url: "https://169.254.169.254/latest/meta-data".to_owned(),
        ..ServerDraft::default()
    };
    let err_ip =
        block_on(service::save_server(&host, &ip_literal, true, None)).expect_err("ip literal");
    assert_eq!(err_ip.code, "connections/host-not-allowed");
    assert_eq!(host.server_count(), 0);
    assert_eq!(host.outbound_count(), 0);

    // Ported DSH form rules: stdio rejected, reserved __jsExpr rejected, duplicate headers rejected,
    // Authorization header with token auth rejected.
    let stdio = ServerDraft {
        name: "local-cmd".to_owned(),
        transport: TransportKind::Stdio,
        url: String::new(),
        ..ServerDraft::default()
    };
    assert_eq!(
        validate_draft(&stdio, &[], &[], AddressPolicy::Production),
        vec![DraftProblem::StdioUnsupported]
    );

    let bad_headers = ServerDraft {
        name: "good-name".to_owned(),
        url: "https://api.example.com/mcp".to_owned(),
        auth: AuthKind::Token,
        token: "tok-1".to_owned(),
        headers: vec![
            DraftHeader {
                key: "__jsExpr".to_owned(),
                value: "1+1".to_owned(),
                secret: false,
                secret_ref: None,
            },
            DraftHeader {
                key: "Authorization".to_owned(),
                value: "Bearer x".to_owned(),
                secret: false,
                secret_ref: None,
            },
        ],
        ..ServerDraft::default()
    };
    let problems = validate_draft(
        &bad_headers,
        &[],
        &["*.example.com".to_owned()],
        AddressPolicy::Production,
    );
    assert!(problems.contains(&DraftProblem::RowKeyReserved));
    assert!(problems.contains(&DraftProblem::AuthorizationHeader));
}

#[test]
fn cleanup_disable_preserves_core_rows_and_delete_data_clears_probe_cache() {
    let mcp = LocalMcpServer::builder("cleanup-srv")
        .tool("echo", "Echo", Some(true), ContractToolResponse::ok)
        .start();

    let host = FakeHost::new(AddressPolicy::LocalTest);
    host.set_setting("allowed-hosts", json!(["127.0.0.1"]));
    let draft = ServerDraft {
        name: "cleanup-srv".to_owned(),
        url: mcp.url(),
        ..ServerDraft::default()
    };
    let saved = block_on(service::save_server(&host, &draft, true, None)).expect("save");
    let _ = block_on(service::probe_server(&host, "cleanup-srv")).expect("probe");
    assert_eq!(host.storage_len(), 1);

    // Stale revision conflict check.
    let conflict = block_on(service::save_server(
        &host,
        &draft,
        true,
        Some(saved.revision + 99),
    ))
    .expect_err("stale revision must fail");
    assert_eq!(conflict.code, "connections/conflict");

    // Disable extension -> calls fail with deactivated, core row remains intact for base MCP tab.
    host.set_aborted(true);
    let after_disable = block_on(service::list_unified(&host)).expect_err("deactivated");
    assert_eq!(after_disable.code, "deactivated");
    assert_eq!(host.server_count(), 1);

    // Diagnose detects missing permission.
    host.set_aborted(false);
    host.revoke("connections.manage");
    let diag = block_on(ConnectionsManager::diagnose(&host));
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "missing_permission");

    // delete_data clears all probe cache entries while preserving core mcp_servers row.
    let removed = block_on(ConnectionsManager::delete_data(&host)).expect("delete_data");
    assert_eq!(removed, 1);
    assert_eq!(host.storage_len(), 0);
    assert_eq!(host.server_count(), 1);
}
