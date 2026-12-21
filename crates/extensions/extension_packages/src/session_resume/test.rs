use super::*;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

struct FakeHost {
    storage: RefCell<BTreeMap<String, Stored>>,
    caps: RefCell<BTreeSet<String>>,
    settings: RefCell<BTreeMap<String, Value>>,
    sessions: RefCell<BTreeMap<String, SessionState>>,
    sent_prompts: RefCell<Vec<(String, String, String)>>,
}

impl FakeHost {
    fn new() -> Self {
        let mut caps = BTreeSet::new();
        caps.insert("sessions.read".to_owned());
        caps.insert("sessions.write".to_owned());

        let mut sessions = BTreeMap::new();
        sessions.insert(
            "sess-12".to_owned(),
            SessionState {
                session_id: "sess-12".to_owned(),
                title: "Refactor auth middleware".to_owned(),
                turn_interrupted: true,
                is_running: false,
            },
        );

        Self {
            storage: RefCell::new(BTreeMap::new()),
            caps: RefCell::new(caps),
            settings: RefCell::new(BTreeMap::new()),
            sessions: RefCell::new(sessions),
            sent_prompts: RefCell::new(Vec::new()),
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

    async fn session_state(&self, session_id: &str) -> Result<SessionState, PackageError> {
        self.sessions
            .borrow()
            .get(session_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "session not found"))
    }

    async fn send_continuation_prompt(
        &self,
        session_id: &str,
        prompt: &str,
        idempotency_key: &str,
    ) -> Result<(), PackageError> {
        self.sent_prompts.borrow_mut().push((
            session_id.to_owned(),
            prompt.to_owned(),
            idempotency_key.to_owned(),
        ));
        Ok(())
    }

    fn has_capability(&self, capability: &str) -> bool {
        self.caps.borrow().contains(capability)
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
fn acceptance_success_auto_resumes_once_and_is_idempotent_on_redelivery() {
    let host = FakeHost::new();
    let event = EventDelivery {
        event_id: "evt-1".to_owned(),
        name: "session.turn-interrupted".to_owned(),
        payload: json!({ "sessionId": "sess-12", "turnActionId": "turn-T1" }),
    };

    // Deliver the exact same event twice (at-least-once delivery)
    let first = block_on(SessionResume::on_event(&host, event.clone())).unwrap();
    let second = block_on(SessionResume::on_event(&host, event)).unwrap();

    assert!(first, "first interruption should auto-resume once");
    assert!(!second, "redelivered event must not send a second prompt");
    assert_eq!(host.sent_prompts.borrow().len(), 1);
    assert!(
        host.sent_prompts.borrow()[0]
            .1
            .contains("Rox was restarted")
    );
    assert_eq!(host.sent_prompts.borrow()[0].2, "resume:sess-12:turn-T1");

    let stored = block_on(host.storage_get("marker/sess-12"))
        .unwrap()
        .unwrap();
    let marker: ResumeMarker = serde_json::from_value(stored.value).unwrap();
    assert_eq!(marker.attempts, 1);
    assert_eq!(marker.status, ResumeStatus::Resumed);
}

#[test]
fn negative_second_failure_requires_explicit_manual_confirmation_no_infinite_loop() {
    let host = FakeHost::new();

    // First failure (turn-T1): auto-resumes ONCE
    block_on(SessionResume::on_event(
        &host,
        EventDelivery {
            event_id: "evt-1".to_owned(),
            name: "session.turn-interrupted".to_owned(),
            payload: json!({ "sessionId": "sess-12", "turnActionId": "turn-T1" }),
        },
    ))
    .unwrap();
    assert_eq!(host.sent_prompts.borrow().len(), 1);

    // Second failure (resumed turn-T2 interrupted again): MUST NOT auto-resume!
    let auto_again = block_on(SessionResume::on_event(
        &host,
        EventDelivery {
            event_id: "evt-2".to_owned(),
            name: "session.turn-interrupted".to_owned(),
            payload: json!({ "sessionId": "sess-12", "turnActionId": "turn-T2" }),
        },
    ))
    .unwrap();
    assert!(!auto_again, "second failure must never auto-resume");
    assert_eq!(
        host.sent_prompts.borrow().len(),
        1,
        "no prompt may be sent automatically after a second failure"
    );

    let stored = block_on(host.storage_get("marker/sess-12"))
        .unwrap()
        .unwrap();
    let marker: ResumeMarker = serde_json::from_value(stored.value).unwrap();
    assert_eq!(marker.status, ResumeStatus::AwaitingDecision);
    assert_eq!(marker.attempts, 1);

    // Even a third failure still stays awaiting-decision (no infinite loop!)
    block_on(SessionResume::on_event(
        &host,
        EventDelivery {
            event_id: "evt-3".to_owned(),
            name: "session.turn-interrupted".to_owned(),
            payload: json!({ "sessionId": "sess-12", "turnActionId": "turn-T3" }),
        },
    ))
    .unwrap();
    assert_eq!(host.sent_prompts.borrow().len(), 1);

    // Explicit manual confirmation resumes once through the queue
    let queued = block_on(SessionResume::apply_manual_decision(
        &host,
        ManualDecision {
            resume: vec!["sess-12".to_owned()],
            dismiss: vec![],
        },
    ))
    .unwrap();
    assert_eq!(queued, 1);

    let resumed = block_on(SessionResume::run_task(
        &host,
        TaskRun {
            contribution_id: "resume-queue".to_owned(),
            run_id: "run-1".to_owned(),
        },
    ))
    .unwrap();
    assert_eq!(resumed, 1);
    assert_eq!(host.sent_prompts.borrow().len(), 2);

    // Inaccessible session -> not_found and 0 prompts
    let err = block_on(SessionResume::on_event(
        &host,
        EventDelivery {
            event_id: "evt-x".to_owned(),
            name: "session.turn-interrupted".to_owned(),
            payload: json!({ "sessionId": "sess-other", "turnActionId": "turn-X" }),
        },
    ))
    .expect_err("inaccessible session must fail");
    assert_eq!(err.code, "not_found");
}

#[test]
fn cleanup_disable_drains_queue_keeps_markers_and_delete_data_wipes_all() {
    let host = FakeHost::new();
    // Put two markers and one queued item
    block_on(
        host.storage_set(
            "marker/sess-12",
            serde_json::to_value(ResumeMarker {
                session_id: "sess-12".to_owned(),
                title: "One".to_owned(),
                turn_action_id: "t1".to_owned(),
                attempts: 1,
                status: ResumeStatus::Queued,
                error_code: None,
                error_detail: None,
                next_retry_at_ms: None,
                backoff_ms: None,
                quota_limited: false,
                updated_at_ms: 1,
            })
            .unwrap(),
            None,
        ),
    )
    .unwrap();
    block_on(
        host.storage_set(
            "marker/sess-99",
            serde_json::to_value(ResumeMarker {
                session_id: "sess-99".to_owned(),
                title: "Two".to_owned(),
                turn_action_id: "t2".to_owned(),
                attempts: 1,
                status: ResumeStatus::AwaitingDecision,
                error_code: None,
                error_detail: None,
                next_retry_at_ms: None,
                backoff_ms: None,
                quota_limited: false,
                updated_at_ms: 1,
            })
            .unwrap(),
            None,
        ),
    )
    .unwrap();
    block_on(host.storage_set("queue/sess-12", json!({"sessionId":"sess-12"}), None)).unwrap();

    // Disable drains queue WITHOUT sending, keeps both markers
    let drained = block_on(SessionResume::on_disable(&host)).unwrap();
    assert_eq!(drained, 1);
    assert!(host.sent_prompts.borrow().is_empty());
    assert!(
        block_on(host.storage_get("queue/sess-12"))
            .unwrap()
            .is_none()
    );
    assert!(
        block_on(host.storage_get("marker/sess-12"))
            .unwrap()
            .is_some()
    );
    assert!(
        block_on(host.storage_get("marker/sess-99"))
            .unwrap()
            .is_some()
    );

    // Explicit delete_data clears all markers/queues/seen keys
    let deleted = block_on(SessionResume::delete_data(&host)).unwrap();
    assert_eq!(deleted, 2);
    assert!(host.storage.borrow().is_empty());
}

#[test]
fn backoff_quota_and_pause_cancel_controls_behave_safely() {
    assert_eq!(compute_backoff_ms(1, 5_000, 300_000), 5_000);
    assert_eq!(compute_backoff_ms(3, 5_000, 300_000), 20_000);
    assert_eq!(compute_backoff_ms(10, 5_000, 30_000), 30_000);
    assert!(is_quota_error("rate_limit", "HTTP 429 quota exceeded"));
    assert!(!is_quota_error("timeout", "network reset"));

    let host = FakeHost::new();
    let marker = ResumeMarker {
        session_id: "sess-12".to_owned(),
        title: "Paused task".to_owned(),
        turn_action_id: "t-pause".to_owned(),
        attempts: 1,
        status: ResumeStatus::Queued,
        error_code: None,
        error_detail: None,
        next_retry_at_ms: None,
        backoff_ms: None,
        quota_limited: false,
        updated_at_ms: 1,
    };
    block_on(host.storage_set(
        "marker/sess-12",
        serde_json::to_value(&marker).unwrap(),
        None,
    ))
    .unwrap();
    block_on(host.storage_set("queue/sess-12", json!({"sessionId":"sess-12"}), None)).unwrap();

    // Paused queue sends zero prompts while preserving queued items
    block_on(SessionResume::set_queue_paused(&host, true)).unwrap();
    let ran = block_on(SessionResume::run_task(
        &host,
        TaskRun {
            contribution_id: "resume-queue".to_owned(),
            run_id: "r-paused".to_owned(),
        },
    ))
    .unwrap();
    assert_eq!(ran, 0);
    assert!(host.sent_prompts.borrow().is_empty());

    // Cancelling marker transitions status to Cancelled and removes queue entry
    assert!(block_on(SessionResume::cancel_marker(&host, "sess-12")).unwrap());
    let stored = block_on(host.storage_get("marker/sess-12"))
        .unwrap()
        .unwrap();
    let updated: ResumeMarker = serde_json::from_value(stored.value).unwrap();
    assert_eq!(updated.status, ResumeStatus::Cancelled);
    assert!(
        block_on(host.storage_get("queue/sess-12"))
            .unwrap()
            .is_none()
    );
}
