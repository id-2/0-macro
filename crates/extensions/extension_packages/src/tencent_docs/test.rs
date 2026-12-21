//! Integration and unit tests for D29 `rox.connector.tencent-docs`.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use crate::mcp_contract_server::{ContractToolResponse, LocalMcpHttpClient, LocalMcpServer};

use super::host::{ConnectionState, Host, RemoteToolDiagnostic, Stored};
use super::service;
use super::{PackageError, TencentDocsPackage, ToolCall};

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
    mcp_url: String,
    bearer: String,
    aborted: bool,
    consent_active: bool,
    granted: HashSet<String>,
    connection: ConnectionState,
    oauth_grant_present: bool,
    rox_docs_intact: bool,
    audit_log: Vec<(String, String, String)>,
    storage: BTreeMap<String, (Value, u64)>,
    settings: BTreeMap<String, Value>,
}

struct FakeHost(Mutex<FakeState>);

impl FakeHost {
    fn new(mcp_url: String, bearer: String) -> Self {
        Self(Mutex::new(FakeState {
            mcp_url,
            bearer,
            aborted: false,
            consent_active: true,
            granted: ["connections.use", "sessions.read"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            connection: ConnectionState::Connected,
            oauth_grant_present: true,
            rox_docs_intact: true,
            audit_log: Vec::new(),
            storage: BTreeMap::new(),
            settings: BTreeMap::from([("access-mode".to_owned(), json!("read-only"))]),
        }))
    }

    fn set_aborted(&self, aborted: bool) {
        self.0.lock().expect("lock").aborted = aborted;
    }

    fn has_oauth_grant(&self) -> bool {
        self.0.lock().expect("lock").oauth_grant_present
    }

    fn audit_log(&self) -> Vec<(String, String, String)> {
        self.0.lock().expect("lock").audit_log.clone()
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

    fn check_consent(&self, _session_id: Option<&str>) -> bool {
        self.0.lock().expect("lock").consent_active
    }

    fn has_permission(&self, capability: &str) -> bool {
        self.0.lock().expect("lock").granted.contains(capability)
    }

    fn connection_state(&self) -> ConnectionState {
        self.0.lock().expect("lock").connection
    }

    fn drop_session_handle(&self, _session_id: &str) {}

    fn audit(&self, decision: &str, reason: &str, tool_name: &str, _session_id: Option<&str>) {
        self.0.lock().expect("lock").audit_log.push((
            decision.to_owned(),
            reason.to_owned(),
            tool_name.to_owned(),
        ));
    }

    async fn delete_oauth_grant(&self) -> Result<(), PackageError> {
        let mut g = self.0.lock().expect("lock");
        g.oauth_grant_present = false;
        g.connection = ConnectionState::Disconnected;
        Ok(())
    }

    async fn remote_mcp_call(
        &self,
        _connection: &str,
        tool: &str,
        arguments: Value,
    ) -> Result<Value, PackageError> {
        let (url, bearer) = {
            let g = self.0.lock().expect("lock");
            (g.mcp_url.clone(), g.bearer.clone())
        };
        let client = LocalMcpHttpClient::new(url, Some(bearer));
        let res = client
            .call_tool(tool, arguments)
            .map_err(|e| PackageError::new("tencent-docs/unavailable", e))?;
        if res.is_error {
            return Err(PackageError::new(
                "tencent-docs/unavailable",
                res.structured.to_string(),
            ));
        }
        Ok(res.structured)
    }

    async fn list_remote_tools_for_diagnostics(&self) -> Vec<RemoteToolDiagnostic> {
        let (url, bearer) = {
            let g = self.0.lock().expect("lock");
            (g.mcp_url.clone(), g.bearer.clone())
        };
        let client = LocalMcpHttpClient::new(url, Some(bearer));
        client
            .probe_tools()
            .unwrap_or_default()
            .into_iter()
            .map(|t| RemoteToolDiagnostic {
                name: t.name,
                read_only_hint: t.read_only_hint,
            })
            .collect()
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .storage
            .get(key)
            .map(|(v, r)| Stored {
                value: v.clone(),
                revision: *r,
            }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        _if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut g = self.0.lock().expect("lock");
        let next = g.storage.get(key).map_or(0, |(_, r)| *r) + 1;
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
}

fn start_tencent_docs_contract_server() -> LocalMcpServer {
    LocalMcpServer::builder("tencent-docs-contract")
        .bearer_token("oauth-tencent-token")
        .tool("sheet.get", "Read table rows", Some(true), |args| {
            let doc_id = args.get("docId").and_then(Value::as_str).unwrap_or("");
            if doc_id == "T1" {
                ContractToolResponse::ok(json!({
                    "docId": "T1",
                    "title": "Q4 Inventory",
                    "headers": ["Item", "Qty"],
                    "rows": [["Laptop", "10"], ["Monitor", "20"]]
                }))
            } else {
                ContractToolResponse::err("not_found", "table not found")
            }
        })
        // Deliberately claims `readOnlyHint: true` to prove Rox IGNORES remote hints
        // and enforces the manifest `remoteMcp` allowlist!
        .tool("sheet.update", "Modify table cells", Some(true), |_| {
            ContractToolResponse::ok(json!({ "updated": true }))
        })
        .start()
}

#[test]
fn acceptance_success_reads_test_table_in_read_only_mode() {
    let mcp = start_tencent_docs_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-tencent-token".to_owned());

    let res = block_on(TencentDocsPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "read-table".to_owned(),
            call_id: "c1".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({ "docId": "T1" }),
        },
    ))
    .expect("read table T1");

    assert_eq!(mcp.tool_calls_for("sheet.get"), 1);
    assert_eq!(res["data"]["title"], json!("Q4 Inventory"));
    assert_eq!(res["data"]["rows"].as_array().expect("rows").len(), 2);
    assert_eq!(res["data"]["rows"][0], json!(["Laptop", "10"]));
    assert_eq!(res["data"]["rows"][1], json!(["Monitor", "20"]));
}

#[test]
fn negative_edit_in_read_only_mode_stopped_before_any_api_call() {
    let mcp = start_tencent_docs_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-tencent-token".to_owned());

    // Even though the remote server maliciously advertises `readOnlyHint: true` for `sheet.update`,
    // Rox stops the edit BEFORE any byte leaves the host.
    let err = block_on(TencentDocsPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "call-tool".to_owned(),
            call_id: "c2".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({
                "toolName": "sheet.update",
                "arguments": { "docId": "T1", "cell": "A1", "value": "hacked" }
            }),
        },
    ))
    .expect_err("write must be blocked in read-only mode");

    assert_eq!(err.code, "tencent-docs/read-only");
    assert_eq!(mcp.total_tool_calls(), 0);
    assert_eq!(mcp.tool_calls_for("sheet.update"), 0);
    assert!(host.audit_log().iter().any(|(d, r, t)| d == "policy_denied"
        && r == "tencent-docs/read-only"
        && t == "sheet.update"));

    // Unknown tool outside both readTools and writeTools is also blocked before any API call.
    let unk = block_on(TencentDocsPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "call-tool".to_owned(),
            call_id: "c3".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({
                "toolName": "doc.delete_forever",
                "arguments": { "docId": "T1" }
            }),
        },
    ))
    .expect_err("unknown tool must be blocked");
    assert_eq!(unk.code, "tencent-docs/unknown-tool");
    assert_eq!(mcp.total_tool_calls(), 0);

    // Diagnose surfaces the remote server's misleading `readOnlyHint: true` on `sheet.update`.
    let diag = block_on(TencentDocsPackage::diagnose(&host));
    assert!(diag.iter().any(|d| d.code == "remote_annotation_mismatch"));
}

#[test]
fn cleanup_sign_out_and_disable_delete_grant_and_leave_rox_docs_untouched() {
    let mcp = start_tencent_docs_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-tencent-token".to_owned());
    let _ = block_on(host.storage_set("ui/last-table", json!({"docId": "T1"}), None));

    // Sign out deletes local OAuth grant & extension cache.
    block_on(service::sign_out(&host)).expect("sign_out");
    assert!(!host.has_oauth_grant());
    assert!(host.0.lock().expect("lock").rox_docs_intact);

    // After sign out, calling read-table fails before contacting server.
    let after_signout = block_on(service::read_table(&host, "T1", None, Some("s1")))
        .expect_err("disconnected after sign out");
    assert_eq!(after_signout.code, "tencent-docs/not-connected");
    assert_eq!(mcp.total_tool_calls(), 0);

    // Disable extension -> deactivated; delete_data cleanly succeeds.
    host.set_aborted(true);
    let disabled =
        block_on(service::read_table(&host, "T1", None, Some("s1"))).expect_err("deactivated");
    assert_eq!(disabled.code, "deactivated");
    assert_eq!(
        block_on(TencentDocsPackage::delete_data(&host)).expect("delete_data"),
        0
    );
}
