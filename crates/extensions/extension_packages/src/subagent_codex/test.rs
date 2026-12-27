use super::*;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

type CliScript = Box<dyn FnMut(&ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError>>;

struct FakeHost {
    storage: RefCell<BTreeMap<String, Stored>>,
    caps: RefCell<BTreeSet<String>>,
    settings: RefCell<BTreeMap<String, Value>>,
    env: BTreeMap<String, String>,
    sessions: BTreeMap<String, SessionInfo>,
    requests: RefCell<Vec<ProviderCliRequest>>,
    active_pids: RefCell<BTreeMap<String, u32>>,
    neighbor_process_alive: RefCell<bool>,
    script: RefCell<CliScript>,
}

impl FakeHost {
    fn new(
        script: impl FnMut(&ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError> + 'static,
    ) -> Self {
        let mut caps = BTreeSet::new();
        caps.insert("sessions.read".to_owned());
        caps.insert("process.launch".to_owned());
        caps.insert("agents.delegate".to_owned());

        let mut env = BTreeMap::new();
        env.insert("PATH".to_owned(), "/usr/local/bin:/usr/bin".to_owned());
        env.insert("HOME".to_owned(), "/Users/dev".to_owned());
        env.insert(
            "ROX_SESSION_TOKEN".to_owned(),
            "secret-rox-token".to_owned(),
        );
        env.insert("ROX_API_KEY".to_owned(), "secret-rox-key".to_owned());
        env.insert("OPENAI_SECRET_VALUE".to_owned(), "sk-secret".to_owned());
        env.insert("DB_PASSWORD".to_owned(), "hunter2".to_owned());
        env.insert(
            "MCP_SERVER_URL".to_owned(),
            "http://127.0.0.1:9999".to_owned(),
        );

        let mut sessions = BTreeMap::new();
        sessions.insert(
            "sess-parent-1".to_owned(),
            SessionInfo {
                session_id: "sess-parent-1".to_owned(),
                working_directory: "/workspace/repo".to_owned(),
                machine_id: Some("mac-1".to_owned()),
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
            neighbor_process_alive: RefCell::new(true),
            script: RefCell::new(Box::new(script)),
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
        let outcome = (self.script.borrow_mut())(&request)?;
        Ok(outcome)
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
fn acceptance_success_ephemeral_answer_lineage_and_no_new_data_access() {
    let host = FakeHost::new(|req| {
        assert_eq!(req.tool_id, "codex");
        assert_eq!(req.argv, vec!["app-server", "--stdio"]);
        assert_eq!(req.acting_session_id, "sess-parent-1");
        // Verify ephemeral: true on thread/start
        let thread_start: Value = serde_json::from_str(&req.stdin_frames[2]).unwrap();
        assert_eq!(thread_start["method"], "thread/start");
        assert_eq!(thread_start["params"]["ephemeral"], json!(true));
        // Verify ZERO secret or Rox env vars leaked (delegation grants NO new data access)
        for key in req.env.keys() {
            let up = key.to_ascii_uppercase();
            assert!(!up.contains("TOKEN"));
            assert!(!up.contains("KEY"));
            assert!(!up.contains("SECRET"));
            assert!(!up.contains("PASSWORD"));
            assert!(!up.starts_with("ROX_"));
            assert!(!up.starts_with("MCP_"));
        }
        assert!(req.env.contains_key("PATH"));

        Ok(ProviderCliOutcome {
            pid: 4201,
            stdout_frames: vec![
                json!({"jsonrpc":"2.0","id":1,"result":{"server":"codex"}}).to_string(),
                json!({"jsonrpc":"2.0","id":2,"result":{"threadId":"thr-ephem-1"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"item/agentMessage","params":{"phase":"commentary","text":"thinking"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"item/agentMessage","params":{"phase":"final_answer","text":"DONE-42"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"turn/completed","params":{}}).to_string(),
            ],
            exit_code: Some(0),
            signal: None,
            cancelled: false,
            http_status: None,
            stderr_logged_bytes: 128,
        })
    });

    let res = block_on(SubagentCodex::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "call-1".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Print DONE-42" }),
        },
    ))
    .expect("delegation should succeed");

    assert_eq!(res["stopReason"], "completed");
    assert_eq!(res["answer"], "DONE-42");
    assert_eq!(res["actingSessionId"], "sess-parent-1");
    assert!(!res.to_string().contains("thinking"));
    assert_eq!(host.requests.borrow().len(), 1);
}

#[test]
fn negative_exit_before_initialize_and_cancel_stops_only_delegated_work() {
    // 1. Failure before initialize -> SUBAGENT_FAILED with fixed-fact diagnostic, no stderr leak
    let host_fail = FakeHost::new(|_| {
        Ok(ProviderCliOutcome {
            pid: 4202,
            stdout_frames: vec![],
            exit_code: Some(1),
            signal: None,
            cancelled: false,
            http_status: None,
            stderr_logged_bytes: 99,
        })
    });
    let err = block_on(SubagentCodex::call_tool(
        &host_fail,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "call-fail".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Run check" }),
        },
    ))
    .expect_err("must fail before initialize");
    assert_eq!(err.code, "SUBAGENT_FAILED");
    assert!(err.detail.contains("stage: initialize"));
    assert!(err.detail.contains("category: unknown"));
    assert!(err.detail.contains("exit code: 1"));

    // 2. Cancel stops ONLY delegated work; neighboring process stays alive
    let host_cancel = FakeHost::new(|_| {
        Ok(ProviderCliOutcome {
            pid: 4203,
            stdout_frames: vec![
                json!({"jsonrpc":"2.0","id":1,"result":{}}).to_string(),
                json!({"jsonrpc":"2.0","id":2,"result":{"threadId":"thr-2"}}).to_string(),
            ],
            exit_code: None,
            signal: Some("SIGTERM".to_owned()),
            cancelled: true,
            http_status: None,
            stderr_logged_bytes: 0,
        })
    });
    host_cancel
        .active_pids
        .borrow_mut()
        .insert("codex-call-cancel".to_owned(), 4203);
    assert!(
        block_on(SubagentCodex::cancel_delegation(
            &host_cancel,
            "codex-call-cancel"
        ))
        .unwrap()
    );
    assert!(host_cancel.active_pids.borrow().is_empty());
    assert!(*host_cancel.neighbor_process_alive.borrow());

    let aborted = block_on(SubagentCodex::call_tool(
        &host_cancel,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "call-cancel".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Long task" }),
        },
    ))
    .expect_err("aborted delegation returns SUBAGENT_ABORTED");
    assert_eq!(aborted.code, "SUBAGENT_ABORTED");

    // 3. Dangerous bypass blocked without machine flag & process.launch revoked -> 0 processes
    host_cancel.settings.borrow_mut().insert(
        "permission-mode".to_owned(),
        json!("bypass-approvals-and-sandbox"),
    );
    let bypass_err = block_on(SubagentCodex::call_tool(
        &host_cancel,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "call-bypass".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Bypass attempt" }),
        },
    ))
    .expect_err("bypass without machine allow_permission_bypass must fail");
    assert_eq!(bypass_err.code, "policy_denied");

    host_cancel.caps.borrow_mut().remove("process.launch");
    let perm_err = block_on(SubagentCodex::call_tool(
        &host_cancel,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "call-noperm".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "No perm" }),
        },
    ))
    .expect_err("revoked process.launch must refuse");
    assert_eq!(perm_err.code, "permission_denied");
    assert_eq!(SubagentCodex::diagnose(&host_cancel).len(), 1);
}

#[test]
fn cleanup_disable_cancels_active_and_delete_data_clears_storage() {
    let host = FakeHost::new(|_| {
        Ok(ProviderCliOutcome {
            pid: 4204,
            stdout_frames: vec![
                json!({"jsonrpc":"2.0","id":1,"result":{}}).to_string(),
                json!({"jsonrpc":"2.0","id":2,"result":{"threadId":"thr-done"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"item/agentMessage","params":{"phase":"final_answer","text":"OK"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"turn/completed","params":{}}).to_string(),
            ],
            exit_code: Some(0),
            signal: None,
            cancelled: false,
            http_status: None,
            stderr_logged_bytes: 0,
        })
    });

    block_on(SubagentCodex::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "done-1".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Finish" }),
        },
    ))
    .unwrap();
    host.active_pids
        .borrow_mut()
        .insert("codex-inflight-1".to_owned(), 4205);

    // Disable cancels in-flight delegations but keeps finished records readable
    let cancelled = block_on(SubagentCodex::on_disable(&host)).unwrap();
    assert_eq!(cancelled, 1);
    assert!(host.active_pids.borrow().is_empty());
    assert!(
        block_on(host.storage_get("delegation/codex-done-1"))
            .unwrap()
            .is_some()
    );

    // Explicit delete-data clears all package storage
    let deleted = block_on(SubagentCodex::delete_data(&host)).unwrap();
    assert!(deleted >= 2);
    assert!(host.storage.borrow().is_empty());
}

#[test]
fn detached_executor_fails_honestly_and_stream_omits_commentary_text() {
    let detached = DetachedProviderCliExecutor;
    let err = block_on(detached.run(ProviderCliRequest {
        delegation_id: "codex-detached".to_owned(),
        acting_session_id: "sess-parent-1".to_owned(),
        tool_id: "codex".to_owned(),
        executable_path: "codex".to_owned(),
        argv: CODEX_ARGV.iter().map(|s| (*s).to_owned()).collect(),
        cwd: "/workspace/repo".to_owned(),
        env: BTreeMap::new(),
        stdin_frames: Vec::new(),
        dispose_grace_ms: 3_000,
    }))
    .expect_err("detached executor must fail honestly");
    assert_eq!(err.code, "EXECUTOR_UNAVAILABLE");

    let host = FakeHost::new(|_| {
        Ok(ProviderCliOutcome {
            pid: 4210,
            stdout_frames: vec![
                json!({"jsonrpc":"2.0","id":1,"result":{"server":"codex"}}).to_string(),
                json!({"jsonrpc":"2.0","id":2,"result":{"threadId":"thr-stream"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"item/agentMessage","params":{"phase":"commentary","text":"secret-thinking"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"item/agentMessage","params":{"phase":"final_answer","text":"FINAL-STREAM"}}).to_string(),
                json!({"jsonrpc":"2.0","method":"turn/completed","params":{}}).to_string(),
            ],
            exit_code: Some(0),
            signal: None,
            cancelled: false,
            http_status: None,
            stderr_logged_bytes: 0,
        })
    });

    block_on(SubagentCodex::call_tool(
        &host,
        ToolCall {
            contribution_id: "subagent-codex".to_owned(),
            call_id: "stream-1".to_owned(),
            session_id: Some("sess-parent-1".to_owned()),
            input: json!({ "task": "Stream test" }),
        },
    ))
    .expect("delegation should succeed");

    let stored = block_on(host.storage_get("stream/codex-stream-1"))
        .unwrap()
        .expect("stream events should be persisted");
    assert!(!stored.value.to_string().contains("secret-thinking"));
    let events: Vec<ProviderStreamEvent> = serde_json::from_value(stored.value).unwrap();
    assert!(events.iter().any(|e| e.kind == ProviderStreamKind::Init));
    assert!(events.iter().any(|e| e.kind == ProviderStreamKind::Result));
}
