use super::*;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

type RoundScript = Box<dyn FnMut(u32, &RoundSessionRequest) -> RoundSessionOutcome>;

struct FakeHost {
    storage: RefCell<BTreeMap<String, Stored>>,
    caps: RefCell<BTreeSet<String>>,
    settings: RefCell<BTreeMap<String, Value>>,
    sessions: BTreeMap<String, SessionInfo>,
    requests: RefCell<Vec<RoundSessionRequest>>,
    stopped_sessions: RefCell<Vec<String>>,
    stop_runs: RefCell<BTreeSet<String>>,
    round_seq: RefCell<u32>,
    script: RefCell<RoundScript>,
}

impl FakeHost {
    fn new(script: impl FnMut(u32, &RoundSessionRequest) -> RoundSessionOutcome + 'static) -> Self {
        let mut caps = BTreeSet::new();
        caps.insert("sessions.read".to_owned());
        caps.insert("sessions.start".to_owned());
        caps.insert("sessions.write".to_owned());

        let mut sessions = BTreeMap::new();
        sessions.insert(
            "sess-parent-10".to_owned(),
            SessionInfo {
                session_id: "sess-parent-10".to_owned(),
                agent_id: "agent-default".to_owned(),
            },
        );

        Self {
            storage: RefCell::new(BTreeMap::new()),
            caps: RefCell::new(caps),
            settings: RefCell::new(BTreeMap::new()),
            sessions,
            requests: RefCell::new(Vec::new()),
            stopped_sessions: RefCell::new(Vec::new()),
            stop_runs: RefCell::new(BTreeSet::new()),
            round_seq: RefCell::new(0),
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

    async fn run_round_session(
        &self,
        request: RoundSessionRequest,
    ) -> Result<RoundSessionOutcome, PackageError> {
        let mut seq = self.round_seq.borrow_mut();
        *seq += 1;
        let round = *seq;
        self.requests.borrow_mut().push(request.clone());
        Ok((self.script.borrow_mut())(round, &request))
    }

    async fn stop_session(&self, session_id: &str) -> Result<bool, PackageError> {
        self.stopped_sessions
            .borrow_mut()
            .push(session_id.to_owned());
        Ok(true)
    }

    async fn is_stop_requested(&self, run_id: &str) -> Result<bool, PackageError> {
        Ok(self.stop_runs.borrow().contains(run_id))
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
fn acceptance_success_two_explicit_passes_distinct_runs_and_bounded_handoff() {
    let host = FakeHost::new(|round, req| {
        assert_eq!(req.acting_session_id, "sess-parent-10");
        assert!(req.hidden_tools.contains(&"ralph".to_owned()));
        assert!(req.exposed_tools.contains(&"ralph-report".to_owned()));
        if round == 1 {
            assert!(req.instructions.contains("Ralph round: 1 of 2."));
            RoundSessionOutcome {
                session_id: "sess-round-1".to_owned(),
                submitted_report: Some(json!({
                    "status": "continue",
                    "summary": "Fixed parser bug",
                    "evidence": ["edited parser.rs"],
                    "nextSteps": ["run tests"],
                    "blocker": ""
                })),
                stopped: false,
            }
        } else {
            assert!(req.instructions.contains("Ralph round: 2 of 2."));
            assert!(req.instructions.contains("run tests"));
            assert!(!req.instructions.contains("SECRET_PARENT_CHAT"));
            RoundSessionOutcome {
                session_id: "sess-round-2".to_owned(),
                submitted_report: Some(json!({
                    "status": "complete",
                    "summary": "All tests pass",
                    "evidence": ["tests pass"],
                    "nextSteps": [],
                    "blocker": ""
                })),
                stopped: false,
            }
        }
    });

    let res = block_on(RalphLoops::call_tool(
        &host,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "loop-2".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Make tests pass", "maxRounds": 2 }),
        },
    ))
    .expect("two-round Ralph loop must succeed");

    assert_eq!(res["agentsStarted"], 2);
    assert_eq!(res["result"]["status"], "complete");
    assert_eq!(res["result"]["roundsStarted"], 2);
    let ids = res["roundSessionIds"].as_array().unwrap();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1], "each round must spawn a distinct session");
}

#[test]
fn negative_global_budget_limit_invalid_report_round_failed_and_nested_guard() {
    // 1. Ceiling 2, request maxRounds 3 -> RALPH_ARGS_INVALID, 0 sessions created
    let host_cap = FakeHost::new(|_, _| unreachable!("no round should run"));
    host_cap
        .settings
        .borrow_mut()
        .insert("max-rounds".to_owned(), json!(2));
    let err = block_on(RalphLoops::call_tool(
        &host_cap,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "over-cap".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Work", "maxRounds": 3 }),
        },
    ))
    .expect_err("must reject maxRounds above ceiling");
    assert_eq!(err.code, "RALPH_ARGS_INVALID");
    assert!(host_cap.requests.borrow().is_empty());

    // 2. Always continue with maxRounds 2 -> budget-limited with strictly 2 sessions
    let host_budget = FakeHost::new(|round, _| RoundSessionOutcome {
        session_id: format!("sess-budget-{round}"),
        submitted_report: Some(json!({
            "status": "continue",
            "summary": format!("Step {round}"),
            "evidence": ["progress"],
            "nextSteps": ["next"],
            "blocker": ""
        })),
        stopped: false,
    });
    let res = block_on(RalphLoops::call_tool(
        &host_budget,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "budget-2".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Endless", "maxRounds": 2 }),
        },
    ))
    .expect("budget-limited returns structured result");
    assert_eq!(res["result"]["status"], "budget-limited");
    assert_eq!(res["result"]["roundsStarted"], 2);
    assert_eq!(host_budget.requests.borrow().len(), 2);

    // 3. Complete with empty evidence -> RALPH_INVALID_RESULT
    let host_bad = FakeHost::new(|round, _| RoundSessionOutcome {
        session_id: format!("sess-bad-{round}"),
        submitted_report: Some(json!({
            "status": "complete",
            "summary": "Claimed done",
            "evidence": [],
            "nextSteps": [],
            "blocker": ""
        })),
        stopped: false,
    });
    let bad_err = block_on(RalphLoops::call_tool(
        &host_bad,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "bad-report".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Check", "maxRounds": 2 }),
        },
    ))
    .expect_err("complete without evidence must fail");
    assert_eq!(bad_err.code, "RALPH_INVALID_RESULT");

    // 4. Round 2 ends without a report -> RALPH_ROUND_FAILED carrying round 1 report
    let host_missing = FakeHost::new(|round, _| {
        if round == 1 {
            RoundSessionOutcome {
                session_id: "sess-m-1".to_owned(),
                submitted_report: Some(json!({
                    "status": "continue",
                    "summary": "Round 1 ok",
                    "evidence": ["step 1"],
                    "nextSteps": ["step 2"],
                    "blocker": ""
                })),
                stopped: false,
            }
        } else {
            RoundSessionOutcome {
                session_id: "sess-m-2".to_owned(),
                submitted_report: None,
                stopped: false,
            }
        }
    });
    let miss_err = block_on(RalphLoops::call_tool(
        &host_missing,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "missing-r2".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Two rounds", "maxRounds": 2 }),
        },
    ))
    .expect_err("round 2 without report must fail");
    assert_eq!(miss_err.code, "RALPH_ROUND_FAILED");
    assert!(miss_err.detail.contains("Round 2"));
    assert_eq!(
        miss_err.last_report.as_ref().map(|r| r.summary.as_str()),
        Some("Round 1 ok")
    );

    // 5. Nested loop guard: calling `ralph` from a recorded round worker is forbidden
    let nested_err = block_on(RalphLoops::call_tool(
        &host_missing,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "nested".to_owned(),
            session_id: Some("sess-m-1".to_owned()),
            input: json!({ "objective": "Nested", "maxRounds": 1 }),
        },
    ))
    .expect_err("nested ralph call must be refused");
    assert_eq!(nested_err.code, "forbidden");
}

#[test]
fn early_stop_and_cleanup_disable_and_delete_data() {
    // Early stop during round 1 of 5 -> RALPH_ABORTED, roundsStarted 1, no round 2
    let host = FakeHost::new(|round, _| {
        assert_eq!(round, 1, "round 2 must never start after early stop");
        RoundSessionOutcome {
            session_id: "sess-early-1".to_owned(),
            submitted_report: None,
            stopped: true,
        }
    });

    let err = block_on(RalphLoops::call_tool(
        &host,
        ToolCall {
            contribution_id: "ralph".to_owned(),
            call_id: "early-stop".to_owned(),
            session_id: Some("sess-parent-10".to_owned()),
            input: json!({ "objective": "Five rounds", "maxRounds": 5 }),
        },
    ))
    .expect_err("early stop must return RALPH_ABORTED");
    assert_eq!(err.code, "RALPH_ABORTED");
    assert_eq!(host.requests.borrow().len(), 1);
    assert_eq!(host.stopped_sessions.borrow().as_slice(), &["sess-early-1"]);

    // Seed an active running loop, then disable -> stops active loop, preserves run record
    let running_record = RalphRunRecord {
        run_id: "ralph-live".to_owned(),
        acting_session_id: "sess-parent-10".to_owned(),
        objective: "Active work".to_owned(),
        max_rounds: 5,
        rounds_started: 1,
        agents_started: 1,
        status: "running".to_owned(),
        rounds: vec![],
        last_report: None,
        active_round_session_id: Some("sess-live-r1".to_owned()),
        created_at_ms: 1,
        finished_at_ms: None,
    };
    block_on(host.storage_set(
        "run/ralph-live",
        serde_json::to_value(&running_record).unwrap(),
        None,
    ))
    .unwrap();

    let stopped = block_on(RalphLoops::on_disable(&host)).unwrap();
    assert_eq!(stopped, 1);
    assert!(
        host.stopped_sessions
            .borrow()
            .contains(&"sess-live-r1".to_owned())
    );
    assert!(
        block_on(host.storage_get("run/ralph-live"))
            .unwrap()
            .is_some()
    );

    // delete_data wipes all package storage
    let deleted = block_on(RalphLoops::delete_data(&host)).unwrap();
    assert!(deleted >= 2);
    assert!(host.storage.borrow().is_empty());
}
