use super::*;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

struct FakeHost {
    storage: RefCell<BTreeMap<String, Stored>>,
    caps: RefCell<BTreeSet<String>>,
    settings: RefCell<BTreeMap<String, Value>>,
    env: BTreeMap<String, String>,
    sessions: BTreeMap<String, SessionInfo>,
    requests: RefCell<Vec<ProviderCliRequest>>,
    active_pids: RefCell<BTreeMap<String, u32>>,
    stderr_sink: RefCell<Vec<String>>,
    next_pid: RefCell<u32>,
    auth_fail_next: RefCell<bool>,
}

impl FakeHost {
    fn new() -> Self {
        let mut caps = BTreeSet::new();
        caps.insert("sessions.read".to_owned());
        caps.insert("process.launch".to_owned());
        caps.insert("agents.delegate".to_owned());

        let mut env = BTreeMap::new();
        env.insert("PATH".to_owned(), "/usr/local/bin:/usr/bin".to_owned());
        env.insert("ROX_SESSION_TOKEN".to_owned(), "tok-secret".to_owned());
        env.insert(
            "ANTHROPIC_SECRET_EXTRA".to_owned(),
            "sk-ant-leak".to_owned(),
        );
        env.insert("MCP_TOKEN".to_owned(), "mcp-secret".to_owned());

        let mut sessions = BTreeMap::new();
        sessions.insert(
            "sess-parent-9".to_owned(),
            SessionInfo {
                session_id: "sess-parent-9".to_owned(),
                working_directory: "/workspace/repo".to_owned(),
                machine_id: Some("mac-9".to_owned()),
                allow_permission_bypass: false,
            },
        );

        Self {
            storage: RefCell::new(BTreeMap::new()),
            caps: RefCell::new(caps),
            settings: RefCell::new(BTreeMap::new()),
            env,
            sessions,
            requests: RefCell::new(Vec::new()),
            active_pids: RefCell::new(BTreeMap::new()),
            stderr_sink: RefCell::new(Vec::new()),
            next_pid: RefCell::new(5000),
            auth_fail_next: RefCell::new(false),
        }
    }
}

impl Host for FakeHost {
    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        Ok(self.storage.borrow().get(key).cloned())
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, PackageError> {
        let mut map = self.storage.borrow_mut();
        let current = map.get(key).map(|s| s.revision).unwrap_or(0);
        if let Some(expected) = if_revision
            && current != expected
        {
            return Err(PackageError::invalid("revision conflict"));
        }
        let next = current + 1;
        map.insert(
            key.to_owned(),
            Stored {
                value,
                revision: next,
            },
        );
        Ok(next)
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage.borrow_mut().remove(key);
        Ok(())
    }

    async fn storage_list(&self, prefix: &str, limit: usize) -> Result<Vec<String>, PackageError> {
        Ok(self
            .storage
            .borrow()
            .keys()
            .filter(|k| k.starts_with(prefix))
            .take(limit)
            .cloned()
            .collect())
    }

    async fn session_info(&self, session_id: &str) -> Result<SessionInfo, PackageError> {
        self.sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "session not found"))
    }

    fn has_capability(&self, capability: &str) -> bool {
        self.caps.borrow().contains(capability)
    }

    fn base_env(&self) -> BTreeMap<String, String> {
        self.env.clone()
    }

    async fn run_provider_cli(
        &self,
        request: ProviderCliRequest,
    ) -> Result<ProviderCliOutcome, PackageError> {
        self.requests.borrow_mut().push(request.clone());
        let mut pid_ref = self.next_pid.borrow_mut();
        *pid_ref += 1;
        let pid = *pid_ref;

        // Fake CLI ALWAYS writes STDERR-MARKER to executor stderr log sink.
        self.stderr_sink
            .borrow_mut()
            .push("STDERR-MARKER raw internal trace".to_owned());

        if *self.auth_fail_next.borrow() {
            *self.auth_fail_next.borrow_mut() = false;
            return Ok(ProviderCliOutcome {
                pid,
                stdout_lines: vec![
                    json!({
                        "type": "result",
                        "subtype": "error_authentication",
                        "is_error": true,
                        "result": "RAW-AUTH-DETAIL-DO-NOT-LEAK"
                    })
                    .to_string(),
                ],
                exit_code: Some(1),
                signal: None,
                cancelled: false,
                auth_failed: true,
                stderr_logged_bytes: 32,
            });
        }

        let reply = request
            .prompt
            .strip_prefix("Reply ")
            .unwrap_or(&request.prompt)
            .to_owned();
        Ok(ProviderCliOutcome {
            pid,
            stdout_lines: vec![
                json!({"type":"system","subtype":"init","session_id":format!("ephem-{pid}")})
                    .to_string(),
                json!({"type":"result","subtype":"success","is_error":false,"result":reply})
                    .to_string(),
            ],
            exit_code: Some(0),
            signal: None,
            cancelled: false,
            auth_failed: false,
            stderr_logged_bytes: 32,
        })
    }

    async fn cancel_provider_cli(&self, delegation_id: &str) -> Result<bool, PackageError> {
        Ok(self
            .active_pids
            .borrow_mut()
            .remove(delegation_id)
            .is_some())
    }

    async fn active_delegations(&self) -> Result<Vec<String>, PackageError> {
        Ok(self.active_pids.borrow().keys().cloned().collect())
    }

    fn setting(&self, key: &str) -> Option<Value> {
        self.settings.borrow().get(key).cloned()
    }

    fn now_ms(&self) -> u64 {
        1_760_000_000_000
    }
}

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(out) => out,
        Poll::Pending => panic!("fake host futures are synchronous"),
    }
}

#[test]
fn acceptance_success_two_delegations_no_shared_history_no_stderr_leak_and_no_new_data_access() {
    let host = FakeHost::new();

    let r1 = block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "c-a".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply A-1" }),
        },
    ))
    .expect("delegation 1 should succeed");

    let r2 = block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "c-b".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply B-2" }),
        },
    ))
    .expect("delegation 2 should succeed");

    assert_eq!(r1["answer"], "A-1");
    assert_eq!(r2["answer"], "B-2");
    assert_eq!(r1["actingSessionId"], "sess-parent-9");
    assert_eq!(r2["actingSessionId"], "sess-parent-9");
    assert_ne!(
        r1["pid"], r2["pid"],
        "two delegations must use distinct PIDs"
    );

    let reqs = host.requests.borrow();
    assert_eq!(reqs.len(), 2);
    // Verify --no-session-persistence and isolated prompts (no shared history)
    for req in reqs.iter() {
        assert_eq!(req.tool_id, "claude");
        assert!(req.argv.contains(&"--no-session-persistence".to_owned()));
        assert!(req.argv.contains(&"AskUserQuestion".to_owned()));
        for k in req.env.keys() {
            let up = k.to_ascii_uppercase();
            assert!(!up.contains("TOKEN"));
            assert!(!up.contains("SECRET"));
            assert!(!up.starts_with("ROX_"));
            assert!(!up.starts_with("MCP_"));
        }
    }
    assert!(!reqs[0].prompt.contains("B-2"));
    assert!(!reqs[1].prompt.contains("A-1"));

    // Verify ZERO stderr leak into results or package storage
    assert!(!r1.to_string().contains("STDERR-MARKER"));
    assert!(!r2.to_string().contains("STDERR-MARKER"));
    for stored in host.storage.borrow().values() {
        assert!(!stored.value.to_string().contains("STDERR-MARKER"));
    }
    assert_eq!(host.stderr_sink.borrow().len(), 2);
}

#[test]
fn negative_auth_error_clear_refusal_and_subsequent_call_succeeds() {
    let host = FakeHost::new();
    *host.auth_fail_next.borrow_mut() = true;

    let err = block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "c-auth".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply X" }),
        },
    ))
    .expect_err("auth error must return clear refusal");

    assert_eq!(err.code, "SUBAGENT_NOT_SIGNED_IN");
    assert!(!err.detail.contains("RAW-AUTH-DETAIL-DO-NOT-LEAK"));
    assert!(!err.detail.contains("STDERR-MARKER"));

    // Subsequent working call succeeds
    let ok = block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "c-ok-after".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply OK-AFTER" }),
        },
    ))
    .expect("subsequent call must succeed");
    assert_eq!(ok["answer"], "OK-AFTER");

    // bypass-permissions blocked without machine flag
    host.settings
        .borrow_mut()
        .insert("permission-mode".to_owned(), json!("bypass-permissions"));
    let bypass_err = block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "c-bypass".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply NO" }),
        },
    ))
    .expect_err("bypass without machine flag must fail");
    assert_eq!(bypass_err.code, "policy_denied");
}

#[test]
fn cleanup_disable_cancels_two_active_and_delete_data_wipes_storage() {
    let host = FakeHost::new();
    block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "done-9".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply FIN" }),
        },
    ))
    .unwrap();

    host.active_pids
        .borrow_mut()
        .insert("claude-run-1".to_owned(), 6001);
    host.active_pids
        .borrow_mut()
        .insert("claude-run-2".to_owned(), 6002);

    let cancelled = block_on(SubagentClaudeCode::on_disable(&host)).unwrap();
    assert_eq!(cancelled, 2);
    assert!(host.active_pids.borrow().is_empty());
    assert!(
        block_on(host.storage_get("delegation/claude-done-9"))
            .unwrap()
            .is_some()
    );

    let deleted = block_on(SubagentClaudeCode::delete_data(&host)).unwrap();
    assert!(deleted >= 2);
    assert!(host.storage.borrow().is_empty());
}

#[test]
fn detached_executor_fails_honestly_and_stream_events_persist_without_stderr() {
    let detached = DetachedProviderCliExecutor;
    let err = block_on(detached.run(ProviderCliRequest {
        delegation_id: "claude-detached".to_owned(),
        acting_session_id: "sess-parent-9".to_owned(),
        tool_id: "claude".to_owned(),
        executable_path: "claude".to_owned(),
        argv: build_argv(PermissionMode::DontAsk, None),
        cwd: "/workspace/repo".to_owned(),
        env: BTreeMap::new(),
        prompt: "hi".to_owned(),
        dispose_grace_ms: 3_000,
    }))
    .expect_err("detached executor must fail honestly");
    assert_eq!(err.code, "EXECUTOR_UNAVAILABLE");

    let host = FakeHost::new();
    block_on(SubagentClaudeCode::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-claude-code".to_owned(),
            call_id: "stream-1".to_owned(),
            session_id: Some("sess-parent-9".to_owned()),
            input: json!({ "task": "Reply STREAM-OK" }),
        },
    ))
    .expect("delegation should succeed");

    let stored = block_on(host.storage_get("stream/claude-stream-1"))
        .unwrap()
        .expect("stream events should be persisted");
    assert!(!stored.value.to_string().contains("STDERR-MARKER"));
    let events: Vec<ProviderStreamEvent> = serde_json::from_value(stored.value).unwrap();
    assert!(events.iter().any(|e| e.kind == ProviderStreamKind::Init));
    assert!(events.iter().any(|e| e.kind == ProviderStreamKind::Result));
}
