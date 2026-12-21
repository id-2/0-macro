//! Unit tests: success, negative, cleanup (contract 15.2). The fake host keys
//! storage by `(profile_id, package_id)` like `extension_shared_data`, refuses
//! calls without a grant, and counts every call. `dispatch_tool` mirrors the
//! platform steps before a handler (P8 `ExtensionToolSet::call`): a disabled
//! install or a missing grant never reaches the handler.

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

use serde_json::{Value, json};

use super::periods::{due_level, valid_intervals};
use super::report::{cut, report_key};
use super::tree::{Task, TaskSource, TaskStatus, measure};
use super::*;

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

const S1: &str = "0190a000-0000-7000-8000-000000000001";
const S2: &str = "0190a000-0000-7000-8000-000000000002";

#[derive(Default)]
struct State {
    profile: String,
    enabled: bool,
    granted: HashSet<&'static str>,
    /// (profile, key) -> (value, revision); key space of one package.
    storage: BTreeMap<(String, String), (Value, u64)>,
    /// Sessions each profile's user can open.
    visible: BTreeMap<String, HashSet<String>>,
    plan: Vec<(String, String)>,
    now: i64,
    aborted: bool,
    model_calls: Vec<ModelRequest>,
    calls: Vec<String>,
    settings: BTreeMap<String, Value>,
}

struct Fake(Mutex<State>);

impl Fake {
    fn new() -> Self {
        let mut state = State {
            profile: "profile-a".into(),
            enabled: true,
            granted: ["sessions.read", "model.call"].into_iter().collect(),
            now: 1_000_000,
            ..State::default()
        };
        state.visible.insert(
            "profile-a".into(),
            [S1.to_owned(), S2.to_owned()].into_iter().collect(),
        );
        state.visible.insert("profile-b".into(), HashSet::new());
        Self(Mutex::new(state))
    }
    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.0.lock().unwrap())
    }
    fn need(&self, method: &str, cap: &'static str) -> Result<(), PackageError> {
        self.with(|s| {
            s.calls.push(method.to_owned());
            if !s.enabled {
                return Err(PackageError::new("deactivated", "install disabled"));
            }
            if !s.granted.contains(cap) {
                return Err(PackageError::new("permission_revoked", cap));
            }
            Ok(())
        })
    }
    fn writes(&self) -> usize {
        self.with(|s| s.calls.iter().filter(|c| *c == "storage.set").count())
    }
    fn keys(&self, profile: &str) -> Vec<String> {
        self.with(|s| {
            s.storage
                .keys()
                .filter(|(p, _)| p == profile)
                .map(|(_, k)| k.clone())
                .collect()
        })
    }
    /// Platform `delete_data`: removes every row of (profile, package).
    fn delete_data(&self, profile: &str) {
        self.with(|s| s.storage.retain(|(p, _), _| p != profile));
    }
}

impl Host for Fake {
    fn now_ms(&self) -> i64 {
        self.with(|s| s.now)
    }
    fn setting(&self, key: &str) -> Option<Value> {
        self.with(|s| s.settings.get(key).cloned())
    }
    fn aborted(&self) -> bool {
        self.with(|s| s.aborted)
    }
    fn storage_get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Stored>, PackageError>> + Send {
        let r = self.with(|s| {
            if !s.enabled {
                return Err(PackageError::new("deactivated", "install disabled"));
            }
            s.calls.push("storage.get".into());
            Ok(s.storage
                .get(&(s.profile.clone(), key.to_owned()))
                .map(|(v, r)| Stored {
                    value: v.clone(),
                    revision: *r,
                }))
        });
        async move { r }
    }
    fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send {
        let r = self.with(|s| {
            if !s.enabled {
                return Err(PackageError::new("deactivated", "install disabled"));
            }
            s.calls.push("storage.set".into());
            let slot = (s.profile.clone(), key.to_owned());
            let current = s.storage.get(&slot).map_or(0, |(_, r)| *r);
            if if_revision.is_some_and(|want| want != current) {
                return Err(PackageError::invalid("revision changed"));
            }
            s.storage.insert(slot, (value, current + 1));
            Ok(current + 1)
        });
        async move { r }
    }
    fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send {
        let r = self.with(|s| {
            s.calls.push("storage.list".into());
            Ok(s.storage
                .keys()
                .filter(|(p, k)| *p == s.profile && k.starts_with(prefix))
                .take(limit as usize)
                .map(|(_, k)| k.clone())
                .collect())
        });
        async move { r }
    }
    fn session_get(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionSnapshot, PackageError>> + Send {
        let r = self.need("sessions.get", "sessions.read").and_then(|()| {
            self.with(|s| {
                let visible = s
                    .visible
                    .get(&s.profile)
                    .is_some_and(|v| v.contains(session_id));
                if visible {
                    Ok(SessionSnapshot {
                        id: session_id.to_owned(),
                        status: "running".into(),
                    })
                } else {
                    Err(PackageError::new("not_found", "session"))
                }
            })
        });
        async move { r }
    }
    fn session_plan(
        &self,
        _session_id: &str,
    ) -> impl Future<Output = Result<SessionPlan, PackageError>> + Send {
        let r = self.need("sessions.plan", "sessions.read").map(|()| {
            self.with(|s| SessionPlan {
                turn: 1,
                entries: s
                    .plan
                    .iter()
                    .map(|(title, status)| SessionPlanEntry {
                        title: title.clone(),
                        status: status.clone(),
                    })
                    .collect(),
            })
        });
        async move { r }
    }
    fn model_complete(
        &self,
        request: ModelRequest,
    ) -> impl Future<Output = Result<String, PackageError>> + Send {
        let r = self.need("model.complete", "model.call").map(|()| {
            self.with(|s| {
                s.model_calls.push(request);
                "Two tasks finished.".to_owned()
            })
        });
        async move { r }
    }
}

/// Steps 1 to 5 of the platform dispatch, then the handler.
fn dispatch_tool(
    host: &Fake,
    call: ToolCall,
    requires: &[&'static str],
) -> Result<Value, PackageError> {
    let refusal = host.with(|s| {
        if !s.enabled {
            return Some(PackageError::new("deactivated", "tool absent"));
        }
        requires
            .iter()
            .find(|c| !s.granted.contains(*c))
            .map(|c| PackageError::new("permission_revoked", *c))
    });
    match refusal {
        Some(error) => Err(error),
        None => block_on(WorkProgress::call_tool(host, call)),
    }
}

fn call(tool: &str, call_id: &str, input: Value) -> ToolCall {
    ToolCall {
        contribution_id: tool.into(),
        call_id: call_id.into(),
        session_id: Some(S1.into()),
        input,
    }
}

fn plan_three(host: &Fake) {
    let input = json!({ "tasks": [
        { "id": "t1", "title": "Read the code" },
        { "id": "t2", "title": "Write the fix" },
        { "id": "t3", "title": "Run the tests" }
    ]});
    dispatch_tool(
        host,
        call("progress-plan", "plan-1", input),
        &["sessions.read"],
    )
    .unwrap();
}

fn done(host: &Fake, call_id: &str, task: &str) -> Result<Value, PackageError> {
    let input = json!({ "updates": [{ "id": task, "status": "done" }] });
    dispatch_tool(
        host,
        call("progress-update", call_id, input),
        &["sessions.read"],
    )
}

fn revisions(result: &Value) -> u64 {
    result["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["revisions"].as_u64().unwrap())
        .sum()
}

#[test]
fn success_two_of_three_leaves_done() {
    let host = Fake::new();
    plan_three(&host);
    done(&host, "c1", "t1").unwrap();
    let out = done(&host, "c2", "t2").unwrap();
    assert_eq!(
        (out["done"].as_u64(), out["total"].as_u64()),
        (Some(2), Some(3))
    );
    assert!((out["progress"].as_f64().unwrap() - 2.0 / 3.0).abs() < 1e-9);
    assert_eq!(revisions(&out), 2);
    let read = dispatch_tool(
        &host,
        call("progress-read", "r1", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(read["tasks"].as_array().unwrap().len(), 3);
    assert_eq!(host.keys("profile-a").len(), 4, "3 task keys + 1 index");
}

#[test]
fn negative_replayed_call_and_unknown_task_change_nothing() {
    let host = Fake::new();
    plan_three(&host);
    done(&host, "c1", "t1").unwrap();
    done(&host, "c2", "t2").unwrap();
    let writes = host.writes();
    let again = done(&host, "c2", "t2").unwrap();
    assert_eq!(again["changed"], 0);
    assert_eq!(revisions(&again), 2);
    let unknown = done(&host, "c3", "t9").unwrap_err();
    assert_eq!(unknown.code, "invalid_input");
    assert_eq!(
        host.writes(),
        writes,
        "no storage write after the replay or the unknown task"
    );
    let out = dispatch_tool(
        &host,
        call("progress-read", "r", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(out["done"], 2);
}

#[test]
fn negative_batch_is_atomic() {
    let host = Fake::new();
    plan_three(&host);
    let input =
        json!({ "updates": [{ "id": "t1", "status": "done" }, { "id": "t9", "status": "done" }] });
    let err = dispatch_tool(
        &host,
        call("progress-update", "c1", input),
        &["sessions.read"],
    )
    .unwrap_err();
    assert_eq!(err.code, "invalid_input");
    let out = dispatch_tool(
        &host,
        call("progress-read", "r", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(out["done"], 0);
}

#[test]
fn negative_write_tool_cannot_target_another_session() {
    let host = Fake::new();
    let input = json!({ "sessionId": S2, "tasks": [{ "id": "t1", "title": "x" }] });
    let err = dispatch_tool(
        &host,
        call("progress-plan", "c1", input),
        &["sessions.read"],
    )
    .unwrap_err();
    assert_eq!(err.code, "forbidden");
    assert_eq!(host.writes(), 0);
}

#[test]
fn negative_cycle_and_group_status_are_refused() {
    let host = Fake::new();
    let cyc = json!({ "tasks": [{ "id": "a", "parent": "b", "title": "a" }, { "id": "b", "parent": "a", "title": "b" }] });
    assert_eq!(
        dispatch_tool(&host, call("progress-plan", "c1", cyc), &["sessions.read"])
            .unwrap_err()
            .code,
        "invalid_input"
    );
    let tree = json!({ "tasks": [{ "id": "g", "title": "group" }, { "id": "l", "parent": "g", "title": "leaf" }] });
    dispatch_tool(&host, call("progress-plan", "c2", tree), &["sessions.read"]).unwrap();
    assert_eq!(done(&host, "c3", "g").unwrap_err().code, "invalid_input");
}

#[test]
fn negative_disabled_package_tool_is_refused_before_the_handler() {
    let host = Fake::new();
    host.with(|s| s.enabled = false);
    assert_eq!(done(&host, "c1", "t1").unwrap_err().code, "deactivated");
    assert!(
        host.with(|s| s.calls.is_empty()),
        "the handler made no host call"
    );
}

#[test]
fn negative_revoked_permission_refuses_and_writes_nothing() {
    let host = Fake::new();
    plan_three(&host);
    host.with(|s| s.granted.remove("sessions.read"));
    let writes = host.writes();
    assert_eq!(
        done(&host, "c1", "t1").unwrap_err().code,
        "permission_revoked"
    );
    // The handler itself also re-checks through sessions.get.
    let direct = block_on(WorkProgress::call_tool(
        &host,
        call(
            "progress-update",
            "c1",
            json!({ "updates": [{ "id": "t1", "status": "done" }] }),
        ),
    ));
    assert_eq!(direct.unwrap_err().code, "permission_revoked");
    assert_eq!(host.writes(), writes);
}

#[test]
fn negative_another_profile_sees_nothing() {
    let host = Fake::new();
    plan_three(&host);
    host.with(|s| s.profile = "profile-b".into());
    let err = dispatch_tool(
        &host,
        call("progress-read", "r", json!({ "sessionId": S1 })),
        &["sessions.read"],
    )
    .unwrap_err();
    assert_eq!(err.code, "not_found");
    // Even with access to the session, profile B's package data is empty.
    host.with(|s| s.visible.get_mut("profile-b").unwrap().insert(S1.into()));
    let out = dispatch_tool(
        &host,
        call("progress-read", "r", json!({ "sessionId": S1 })),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(out["total"], 0);
    assert!(host.keys("profile-b").is_empty());
}

#[test]
fn cleanup_disable_keeps_data_and_delete_data_clears_it() {
    let host = Fake::new();
    plan_three(&host);
    done(&host, "c1", "t1").unwrap();
    done(&host, "c2", "t2").unwrap();
    host.with(|s| s.enabled = false);
    assert_eq!(done(&host, "c3", "t3").unwrap_err().code, "deactivated");
    assert_eq!(host.keys("profile-a").len(), 4, "disable keeps data");
    host.with(|s| s.enabled = true);
    let out = dispatch_tool(
        &host,
        call("progress-read", "r", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(
        (out["done"].as_u64(), out["total"].as_u64()),
        (Some(2), Some(3))
    );
    host.delete_data("profile-a");
    let out = dispatch_tool(
        &host,
        call("progress-read", "r2", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(out["total"], 0);
    assert!(host.keys("profile-a").is_empty());
}

#[test]
fn event_mirrors_acp_plan_and_redelivery_is_a_no_op() {
    let host = Fake::new();
    host.with(|s| {
        s.plan = vec![
            ("Read".into(), "completed".into()),
            ("Fix".into(), "in_progress".into()),
        ]
    });
    let event = EventDelivery {
        event_id: "e1".into(),
        name: "session.plan-updated".into(),
        payload: json!({ "sessionId": S1, "turn": 1 }),
    };
    block_on(WorkProgress::on_event(&host, event.clone())).unwrap();
    let writes = host.writes();
    block_on(WorkProgress::on_event(&host, event)).unwrap();
    assert_eq!(host.writes(), writes);
    host.with(|s| s.plan = vec![("Read".into(), "completed".into())]);
    let next = EventDelivery {
        event_id: "e2".into(),
        name: "session.plan-updated".into(),
        payload: json!({ "sessionId": S1 }),
    };
    block_on(WorkProgress::on_event(&host, next)).unwrap();
    let out = dispatch_tool(
        &host,
        call("progress-read", "r", json!({})),
        &["sessions.read"],
    )
    .unwrap();
    assert_eq!(
        (out["done"].as_u64(), out["total"].as_u64()),
        (Some(1), Some(1)),
        "plan-2 retired"
    );
}

#[test]
fn report_one_model_call_per_due_report_and_no_repeat() {
    let host = Fake::new();
    plan_three(&host);
    done(&host, "c1", "t1").unwrap();
    host.with(|s| s.now += 16 * 60_000);
    let run = TaskRun {
        contribution_id: "report-timer".into(),
        run_id: "run-1".into(),
    };
    block_on(WorkProgress::run_task(&host, run.clone())).unwrap();
    block_on(WorkProgress::run_task(&host, run)).unwrap();
    let calls = host.with(|s| s.model_calls.clone());
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].session_id, S1);
    assert_eq!(calls[0].max_response_bytes, REPORT_RESPONSE_BYTES);
    assert!(calls[0].prompt.contains("1 of 3 tasks done"));
    assert!(
        host.keys("profile-a")
            .iter()
            .any(|k| k.starts_with(&format!("report/{S1}/0/")))
    );
}

#[test]
fn report_run_stops_on_revoked_model_call_and_on_abort() {
    let host = Fake::new();
    plan_three(&host);
    host.with(|s| {
        s.now += 16 * 60_000;
        s.granted.remove("model.call");
    });
    let run = TaskRun {
        contribution_id: "report-timer".into(),
        run_id: "run-1".into(),
    };
    assert_eq!(
        block_on(WorkProgress::run_task(&host, run.clone()))
            .unwrap_err()
            .code,
        "permission_revoked"
    );
    assert!(
        !host
            .keys("profile-a")
            .iter()
            .any(|k| k.starts_with("report/"))
    );
    host.with(|s| {
        s.granted.insert("model.call");
        s.aborted = true;
    });
    assert_eq!(
        block_on(WorkProgress::run_task(&host, run))
            .unwrap_err()
            .code,
        "deactivated"
    );
    assert!(host.with(|s| s.model_calls.is_empty()));
}

#[test]
fn measure_weights_and_retired_tasks() {
    let task = |id: &str, parent: Option<&str>, weight, status| Task {
        id: id.into(),
        parent: parent.map(Into::into),
        title: id.into(),
        weight,
        status,
        note: String::new(),
        source: TaskSource::Agent,
        revisions: 0,
        updated_at: 0,
        applied: vec![],
    };
    let tasks = vec![
        task("a", None, 3, TaskStatus::Done),
        task("b", None, 1, TaskStatus::Pending),
        task("c", None, 5, TaskStatus::Retired),
    ];
    let root = measure(&tasks)[&None];
    assert!((root.progress - 0.75).abs() < 1e-9);
    assert_eq!((root.done, root.total), (1, 2));
}

#[test]
fn periods_validate_and_pick_the_highest_due_level() {
    assert!(valid_intervals(&[15, 60, 240]));
    assert!(!valid_intervals(&[60, 15]));
    assert!(!valid_intervals(&[5]));
    assert!(!valid_intervals(&[15, 20_000]));
    let m = 60_000;
    assert_eq!(
        due_level(&[15, 60], &[], 0, 10 * m, 61 * m),
        Some((1, 0, 61 * m))
    );
    assert_eq!(
        due_level(&[15, 60], &[50 * m, 0], 0, 40 * m, 70 * m),
        Some((1, 0, 70 * m))
    );
    assert_eq!(
        due_level(&[15], &[50 * m], 0, 40 * m, 70 * m),
        None,
        "nothing changed since the last report"
    );
    assert_eq!(report_key(S1, 0, 5), format!("report/{S1}/0/5"));
    assert_eq!(cut("ёж", 3), "ё");
    assert_eq!(
        super::report::parse_intervals("15, 60 240"),
        Some(vec![15, 60, 240])
    );
    assert_eq!(super::report::parse_intervals("60, 15"), None);
    assert_eq!(super::report::parse_intervals("x"), None);
}
