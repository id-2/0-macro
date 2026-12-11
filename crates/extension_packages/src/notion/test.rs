//! Integration and unit tests for D18 `rox.ext.notion`.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use crate::mcp_contract_server::{ContractToolResponse, LocalMcpHttpClient, LocalMcpServer};

use super::host::{ConnectionState, Host, Stored};
use super::service;
use super::{NotionPackage, PackageError, ToolCall};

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
    storage: BTreeMap<String, (Value, u64)>,
    search_index: Vec<String>,
    cache: BTreeMap<String, String>,
    settings: BTreeMap<String, Value>,
    audit_log: Vec<(String, String)>,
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
            storage: BTreeMap::new(),
            search_index: Vec::new(),
            cache: BTreeMap::new(),
            settings: BTreeMap::from([("max-block-bytes".to_owned(), json!(65_536))]),
            audit_log: Vec::new(),
        }))
    }

    fn set_aborted(&self, aborted: bool) {
        self.0.lock().expect("lock").aborted = aborted;
    }

    fn set_setting(&self, key: &str, value: Value) {
        self.0
            .lock()
            .expect("lock")
            .settings
            .insert(key.to_owned(), value);
    }

    fn contains_anywhere(&self, needle: &str) -> bool {
        let g = self.0.lock().expect("lock");
        let in_storage = g
            .storage
            .iter()
            .any(|(k, (v, _))| k.contains(needle) || v.to_string().contains(needle));
        let in_index = g.search_index.iter().any(|s| s.contains(needle));
        let in_cache = g
            .cache
            .iter()
            .any(|(k, v)| k.contains(needle) || v.contains(needle));
        in_storage || in_index || in_cache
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

    fn audit(&self, decision: &str, reason: &str, _session_id: Option<&str>) {
        self.0
            .lock()
            .expect("lock")
            .audit_log
            .push((decision.to_owned(), reason.to_owned()));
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
            .map_err(|e| PackageError::new("notion/upstream-unavailable", e))?;
        Ok(res.structured)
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

fn start_notion_contract_server() -> LocalMcpServer {
    // P1 is shared with the test grant; P2 exists on the workspace outside the grant.
    LocalMcpServer::builder("notion-official-contract")
        .bearer_token("oauth-notion-token")
        .tool("get_page", "Get Notion page metadata", Some(true), |args| {
            let page_id = args.get("pageId").and_then(Value::as_str).unwrap_or("");
            if page_id == "P1" {
                ContractToolResponse::ok(json!({
                    "pageId": "P1",
                    "title": "Q4 Launch Plan",
                    "lastEditedTime": "2026-12-10T10:00:00Z",
                    "url": "https://www.notion.so/Q4-Launch-Plan-P1"
                }))
            } else {
                // Out-of-scope page P2 returns provider notFound without leaking content.
                ContractToolResponse::ok(json!({ "notFound": true }))
            }
        })
        .tool(
            "get_block",
            "Get Notion block content",
            Some(true),
            |args| {
                let page_id = args.get("pageId").and_then(Value::as_str).unwrap_or("");
                let block_id = args.get("blockId").and_then(Value::as_str).unwrap_or("");
                match (page_id, block_id) {
                    ("P1", "B1") => ContractToolResponse::ok(json!({
                        "blockId": "B1",
                        "type": "paragraph",
                        "text": "Hello"
                    })),
                    ("P1", "B_HUGE") => ContractToolResponse::ok(json!({
                        "blockId": "B_HUGE",
                        "type": "paragraph",
                        "text": "X".repeat(4096)
                    })),
                    _ => ContractToolResponse::ok(json!({ "notFound": true })),
                }
            },
        )
        .start()
}

#[test]
fn acceptance_success_attach_page_and_read_block_without_caching_body() {
    let mcp = start_notion_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-notion-token".to_owned());

    let attached = block_on(service::attach_page(&host, "P1", Some("s1"))).expect("attach P1");
    assert_eq!(attached.page_id, "P1");
    assert_eq!(attached.title, "Q4 Launch Plan");
    assert_eq!(
        block_on(service::list_attached_pages(&host))
            .expect("list")
            .len(),
        1
    );

    let out = block_on(NotionPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "read-block".to_owned(),
            call_id: "call-1".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({ "pageId": "P1", "blockId": "B1" }),
        },
    ))
    .expect("read B1");

    assert_eq!(out["data"]["text"], json!("Hello"));
    assert_eq!(out["data"]["pageTitle"], json!("Q4 Launch Plan"));
    assert_eq!(mcp.tool_calls_for("get_block"), 1);

    // Block body text is NEVER cached in extension storage, search index, or cache.
    assert!(!host.contains_anywhere("Hello"));
}

#[test]
fn negative_out_of_scope_doc_is_neither_found_nor_cached() {
    let mcp = start_notion_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-notion-token".to_owned());

    // Attempting to attach out-of-scope P2 fails with notion/page-not-found.
    let attach_err =
        block_on(service::attach_page(&host, "P2", Some("s1"))).expect_err("P2 outside grant");
    assert_eq!(attach_err.code, "notion/page-not-found");
    assert!(
        block_on(service::list_attached_pages(&host))
            .expect("list")
            .is_empty()
    );

    // Reading P2 fails immediately with notion/page-not-attached and makes 0 get_block requests!
    let read_err = block_on(NotionPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "read-block".to_owned(),
            call_id: "call-2".to_owned(),
            session_id: Some("s1".to_owned()),
            input: json!({ "pageId": "P2", "blockId": "B2" }),
        },
    ))
    .expect_err("unattached P2 must fail");
    assert_eq!(read_err.code, "notion/page-not-attached");
    assert_eq!(mcp.tool_calls_for("get_block"), 0);

    // Neither P2's id nor any secret text exists in extension storage, search index, or cache.
    assert!(!host.contains_anywhere("P2"));
    assert!(!host.contains_anywhere("CONFIDENTIAL-P2-SECRET"));

    // Also verify max-block-bytes limit enforcement.
    let _ = block_on(service::attach_page(&host, "P1", Some("s1"))).expect("attach P1");
    host.set_setting("max-block-bytes", json!(1024));
    let too_large = block_on(service::read_block(&host, "P1", "B_HUGE", Some("s1")))
        .expect_err("block exceeds limit");
    assert_eq!(too_large.code, "notion/block-too-large");
}

#[test]
fn cleanup_disable_keeps_attached_list_and_blocks_requests_delete_data_clears() {
    let mcp = start_notion_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-notion-token".to_owned());

    let _ = block_on(service::attach_page(&host, "P1", Some("s1"))).expect("attach P1");
    let calls_before = mcp.total_tool_calls();

    // Disable extension -> 0 new requests reach MCP server, attachedPages stays stored.
    host.set_aborted(true);
    let err = block_on(service::read_block(&host, "P1", "B1", Some("s1"))).expect_err("disabled");
    assert_eq!(err.code, "deactivated");
    assert_eq!(mcp.total_tool_calls(), calls_before);

    host.set_aborted(false);
    assert_eq!(
        block_on(service::list_attached_pages(&host))
            .expect("list after re-enable")
            .len(),
        1
    );

    // delete_data wipes attachedPages completely.
    let removed = block_on(NotionPackage::delete_data(&host)).expect("delete_data");
    assert_eq!(removed, 1);
    assert!(
        block_on(service::list_attached_pages(&host))
            .expect("empty")
            .is_empty()
    );
}
