//! Integration and unit tests for D17 `rox.ext.linear`.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use crate::mcp_contract_server::{ContractToolResponse, LocalMcpHttpClient, LocalMcpServer};

use super::host::{ConnectionState, Host, Stored};
use super::service;
use super::{EventDelivery, LinearPackage, PackageError, ToolCall};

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
    warm_sessions: HashSet<String>,
    audit_log: Vec<(String, String, Option<String>)>,
    storage: BTreeMap<String, (Value, u64)>,
    settings: BTreeMap<String, Value>,
    core_grant_present: bool,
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
            warm_sessions: HashSet::new(),
            audit_log: Vec::new(),
            storage: BTreeMap::new(),
            settings: BTreeMap::from([(
                "issue-card-fields".to_owned(),
                json!("state,assignee,priority,labels"),
            )]),
            core_grant_present: true,
        }))
    }

    fn revoke_consent(&self) {
        let mut g = self.0.lock().expect("lock");
        g.consent_active = false;
        g.granted.remove("connections.use");
    }

    fn warm_session(&self, sid: &str) {
        self.0
            .lock()
            .expect("lock")
            .warm_sessions
            .insert(sid.to_owned());
    }

    fn has_warm_session(&self, sid: &str) -> bool {
        self.0.lock().expect("lock").warm_sessions.contains(sid)
    }

    fn audit_log(&self) -> Vec<(String, String, Option<String>)> {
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

    fn drop_session_handle(&self, session_id: &str) {
        self.0
            .lock()
            .expect("lock")
            .warm_sessions
            .remove(session_id);
    }

    fn audit(&self, decision: &str, reason: &str, session_id: Option<&str>) {
        self.0.lock().expect("lock").audit_log.push((
            decision.to_owned(),
            reason.to_owned(),
            session_id.map(ToOwned::to_owned),
        ));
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
            .map_err(|e| PackageError::new("linear/upstream-unavailable", e))?;
        if res.is_error {
            return Err(PackageError::new(
                "linear/issue-not-found",
                res.structured.to_string(),
            ));
        }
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

fn start_linear_contract_server() -> LocalMcpServer {
    LocalMcpServer::builder("linear-official-contract")
        .bearer_token("oauth-linear-token")
        .tool(
            "get_issue",
            "Fetch one Linear issue by key",
            Some(true),
            |args| {
                let key = args.get("key").and_then(Value::as_str).unwrap_or("");
                if key == "ENG-1" {
                    ContractToolResponse::ok(json!({
                        "key": "ENG-1",
                        "title": "Fix login",
                        "state": "In Progress",
                        "assignee": "Alice",
                        "priority": "High",
                        "labels": ["auth", "p1"],
                        "url": "https://linear.app/acme/issue/ENG-1"
                    }))
                } else {
                    ContractToolResponse::ok(json!({ "notFound": true }))
                }
            },
        )
        .tool("create_issue", "Create a Linear issue", Some(false), |_| {
            ContractToolResponse::ok(json!({ "created": true }))
        })
        .tool(
            "get_team_context",
            "Fetch Linear team context",
            Some(true),
            |args| {
                ContractToolResponse::ok(json!({
                    "team": { "key": args.get("teamKey").and_then(Value::as_str).unwrap_or("ENG"), "name": "Engineering" },
                    "states": ["Backlog", "Todo", "In Progress", "In Review", "Done"],
                    "url": "https://linear.app/acme/team/ENG"
                }))
            },
        )
        .tool(
            "search_issues",
            "Search Linear issues",
            Some(true),
            |args| {
                ContractToolResponse::ok(json!({
                    "issues": [{
                        "key": "ENG-1",
                        "title": format!("Match for {}", args.get("query").and_then(Value::as_str).unwrap_or("")),
                        "state": "In Progress",
                        "assignee": "Alice",
                        "url": "https://linear.app/acme/issue/ENG-1"
                    }]
                }))
            },
        )
        .tool("list_issues", "List Linear issues", Some(true), |_| {
            ContractToolResponse::ok(json!({
                "issues": [{
                    "key": "ENG-2",
                    "title": "Add audit log",
                    "state": "Todo",
                    "assignee": "Bob",
                    "url": "https://linear.app/acme/issue/ENG-2"
                }]
            }))
        })
        .tool("list_projects", "List Linear projects", Some(true), |_| {
            ContractToolResponse::ok(json!({
                "projects": [{
                    "id": "proj-1",
                    "name": "Core Parity",
                    "state": "started",
                    "url": "https://linear.app/acme/project/core-parity"
                }]
            }))
        })
        .tool("get_cycle", "Get Linear cycle", Some(true), |args| {
            ContractToolResponse::ok(json!({
                "id": args.get("cycleId").and_then(Value::as_str).unwrap_or("cyc-1"),
                "name": "Cycle 42",
                "issues": [{ "key": "ENG-1", "title": "Fix login" }]
            }))
        })
        .tool("run_view", "Run Linear saved view", Some(true), |args| {
            ContractToolResponse::ok(json!({
                "viewId": args.get("viewId").and_then(Value::as_str).unwrap_or("view-1"),
                "issues": [{ "key": "ENG-3", "title": "Saved view item" }]
            }))
        })
        .tool(
            "create_comment",
            "Add comment to Linear issue",
            Some(false),
            |args| {
                ContractToolResponse::ok(json!({
                    "id": "cmt-1",
                    "key": args.get("key").and_then(Value::as_str).unwrap_or(""),
                    "body": args.get("body").and_then(Value::as_str).unwrap_or("")
                }))
            },
        )
        .tool(
            "update_issue",
            "Update state or assignee of Linear issue",
            Some(false),
            |args| {
                ContractToolResponse::ok(json!({
                    "key": args.get("key").and_then(Value::as_str).unwrap_or(""),
                    "state": args.get("state").and_then(Value::as_str).unwrap_or("In Progress"),
                    "assignee": args.get("assignee").and_then(Value::as_str).unwrap_or("Alice")
                }))
            },
        )
        .start()
}

#[test]
fn acceptance_success_find_issue_by_key_and_render_payload() {
    let mcp = start_linear_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-linear-token".to_owned());
    host.warm_session("session-1");

    let out = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "find-issue".to_owned(),
            call_id: "call-1".to_owned(),
            session_id: Some("session-1".to_owned()),
            input: json!({ "key": "ENG-1" }),
        },
    ))
    .expect("find ENG-1");

    assert_eq!(out["data"]["key"], json!("ENG-1"));
    assert_eq!(out["data"]["title"], json!("Fix login"));
    assert_eq!(out["data"]["state"], json!("In Progress"));
    assert_eq!(out["data"]["assignee"], json!("Alice"));
    assert_eq!(
        out["data"]["url"],
        json!("https://linear.app/acme/issue/ENG-1")
    );
    assert!(
        out["text"]
            .as_str()
            .expect("text fallback")
            .contains("ENG-1: Fix login")
    );
    assert_eq!(mcp.tool_calls_for("get_issue"), 1);
}

#[test]
fn negative_consent_revocation_cuts_off_previous_session_immediately() {
    let mcp = start_linear_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-linear-token".to_owned());

    // Session S opened BEFORE revocation succeeds once and has a warm session handle.
    host.warm_session("session-S");
    let first = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "find-issue".to_owned(),
            call_id: "call-before".to_owned(),
            session_id: Some("session-S".to_owned()),
            input: json!({ "key": "ENG-1" }),
        },
    ))
    .expect("call before revocation succeeds");
    assert_eq!(first["data"]["key"], json!("ENG-1"));
    assert_eq!(mcp.tool_calls_for("get_issue"), 1);

    // Revoke consent for `rox.ext.linear`.
    host.revoke_consent();

    // Previous session S calls `find-issue` again -> immediately denied with 0 new server calls.
    let revoked = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "find-issue".to_owned(),
            call_id: "call-after".to_owned(),
            session_id: Some("session-S".to_owned()),
            input: json!({ "key": "ENG-1" }),
        },
    ))
    .expect_err("previous session must lose access immediately");

    assert_eq!(revoked.code, "linear/consent-revoked");
    assert_eq!(mcp.tool_calls_for("get_issue"), 1);
    assert!(!host.has_warm_session("session-S"));
    assert!(host.audit_log().iter().any(|(d, r, s)| d == "deny"
        && r == "linear/consent-revoked"
        && s.as_deref() == Some("session-S")));

    // Non-allowlisted write tool is also blocked before reaching server.
    let mcp2 = start_linear_contract_server();
    let host2 = FakeHost::new(mcp2.url(), "oauth-linear-token".to_owned());
    let write_err = block_on(service::call_remote_tool(
        &host2,
        "create_issue",
        json!({ "title": "unauthorized" }),
        Some("session-2"),
    ))
    .expect_err("write tool not in readTools");
    assert_eq!(write_err.code, "permission_denied");
    assert_eq!(mcp2.total_tool_calls(), 0);

    // Invalid issue key fails before any request.
    let bad_key = block_on(service::find_issue(&host2, "bad key!", Some("session-2")))
        .expect_err("invalid key");
    assert_eq!(bad_key.code, "linear/invalid-key");
    assert_eq!(mcp2.total_tool_calls(), 0);
}

#[test]
fn cleanup_session_close_diagnose_and_delete_data_preserve_core_grant() {
    let mcp = start_linear_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-linear-token".to_owned());
    host.warm_session("session-9");
    let _ = block_on(host.storage_set("recent/ENG-1", json!({"key": "ENG-1"}), None));

    // session.closed drops cached session handle.
    block_on(LinearPackage::on_event(
        &host,
        EventDelivery {
            event_id: "ev-1".to_owned(),
            name: "session.closed".to_owned(),
            payload: json!({ "sessionId": "session-9" }),
        },
    ))
    .expect("on_event");
    assert!(!host.has_warm_session("session-9"));

    // Healthy diagnose -> empty; revoked -> consent_revoked.
    assert!(block_on(LinearPackage::diagnose(&host)).is_empty());
    host.revoke_consent();
    let diag = block_on(LinearPackage::diagnose(&host));
    assert_eq!(diag.len(), 1);
    assert_eq!(diag[0].code, "consent_revoked");

    // delete_data clears extension storage while core OAuth grant stays untouched.
    let removed = block_on(LinearPackage::delete_data(&host)).expect("delete_data");
    assert_eq!(removed, 1);
    assert!(host.0.lock().expect("lock").core_grant_present);
}

#[test]
fn full_11_tool_suite_and_write_allowlist_checks() {
    let mcp = start_linear_contract_server();
    let host = FakeHost::new(mcp.url(), "oauth-linear-token".to_owned());

    let team = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "team-context".to_owned(),
            call_id: "c-team".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "teamKey": "ENG" }),
        },
    ))
    .expect("team-context");
    assert_eq!(team["team"]["key"], json!("ENG"));

    let search = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "search-issues".to_owned(),
            call_id: "c-search".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "query": "login", "teamKey": "ENG" }),
        },
    ))
    .expect("search-issues");
    assert_eq!(search["count"], json!(1));

    let list = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "list-issues".to_owned(),
            call_id: "c-list".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "teamKey": "ENG", "state": "Todo" }),
        },
    ))
    .expect("list-issues");
    assert_eq!(list["issues"][0]["key"], json!("ENG-2"));

    let projects = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "list-projects".to_owned(),
            call_id: "c-proj".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "teamKey": "ENG" }),
        },
    ))
    .expect("list-projects");
    assert_eq!(projects["projects"][0]["name"], json!("Core Parity"));

    let cycle = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "get-cycle".to_owned(),
            call_id: "c-cyc".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "cycleId": "cyc-42", "includeIssues": true }),
        },
    ))
    .expect("get-cycle");
    assert_eq!(cycle["id"], json!("cyc-42"));

    let view = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "run-view".to_owned(),
            call_id: "c-view".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "viewId": "view-9" }),
        },
    ))
    .expect("run-view");
    assert_eq!(view["viewId"], json!("view-9"));

    let comment = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "comment-issue".to_owned(),
            call_id: "c-cmt".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "key": "ENG-1", "body": "Verified fix in local build." }),
        },
    ))
    .expect("comment-issue");
    assert_eq!(comment["id"], json!("cmt-1"));

    let updated = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "update-issue".to_owned(),
            call_id: "c-upd".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "key": "ENG-1", "state": "In Review", "assignee": "Bob" }),
        },
    ))
    .expect("update-issue");
    assert_eq!(updated["state"], json!("In Review"));

    let bound = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "bind-thread".to_owned(),
            call_id: "c-bind".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "key": "ENG-1" }),
        },
    ))
    .expect("bind-thread");
    assert_eq!(bound["binding"]["issueKey"], json!("ENG-1"));

    let work = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "record-thread-work".to_owned(),
            call_id: "c-work".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({
                "key": "ENG-1",
                "status": "in_progress",
                "summary": "Added state update validation."
            }),
        },
    ))
    .expect("record-thread-work");
    assert_eq!(work["count"], json!(1));

    // Write helper refuses non-allowlisted tools such as create_issue.
    let denied_write = block_on(service::call_remote_write_tool(
        &host,
        "create_issue",
        json!({ "title": "blocked" }),
        Some("session-11"),
    ))
    .expect_err("create_issue must remain denied");
    assert_eq!(denied_write.code, "permission_denied");

    // Revoked consent denies local thread-work writes immediately.
    host.revoke_consent();
    let denied_local = block_on(LinearPackage::call_tool(
        &host,
        ToolCall {
            contribution_id: "record-thread-work".to_owned(),
            call_id: "c-work-denied".to_owned(),
            session_id: Some("session-11".to_owned()),
            input: json!({ "summary": "should fail" }),
        },
    ))
    .expect_err("revoked consent must block record-thread-work");
    assert_eq!(denied_local.code, "linear/consent-revoked");

    // All 11 tools plus onSessionClosed are listed in HANDLERS.
    assert_eq!(LinearPackage::HANDLERS.len(), 12);
}
