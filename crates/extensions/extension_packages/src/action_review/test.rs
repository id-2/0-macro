use super::*;
use serde_json::Value;
use serde_json::json;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

struct FakeHost {
    storage: RefCell<BTreeMap<String, Stored>>,
    caps: RefCell<BTreeSet<String>>,
    settings: RefCell<BTreeMap<String, Value>>,
    visible_sessions: BTreeSet<String>,
    model_reply: RefCell<Result<String, PackageError>>,
    model_calls: RefCell<usize>,
    inflight_reviews: RefCell<usize>,
    enabled: RefCell<bool>,
}

impl FakeHost {
    fn new(reply: Result<&str, PackageError>) -> Self {
        let mut caps = BTreeSet::new();
        caps.insert("sessions.read".to_owned());
        caps.insert("model.call".to_owned());

        let mut visible = BTreeSet::new();
        visible.insert("sess-11".to_owned());

        Self {
            storage: RefCell::new(BTreeMap::new()),
            caps: RefCell::new(caps),
            settings: RefCell::new(BTreeMap::new()),
            visible_sessions: visible,
            model_reply: RefCell::new(reply.map(str::to_owned)),
            model_calls: RefCell::new(0),
            inflight_reviews: RefCell::new(0),
            enabled: RefCell::new(true),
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

    async fn session_exists(&self, session_id: &str) -> Result<bool, PackageError> {
        Ok(self.visible_sessions.contains(session_id))
    }

    fn has_capability(&self, capability: &str) -> bool {
        self.caps.borrow().contains(capability)
    }

    async fn model_complete(
        &self,
        _session_id: &str,
        _system_prompt: &str,
        _user_prompt: &str,
    ) -> Result<String, PackageError> {
        *self.model_calls.borrow_mut() += 1;
        self.model_reply.borrow().clone()
    }

    async fn cancel_inflight_reviews(&self) -> Result<usize, PackageError> {
        let mut count = self.inflight_reviews.borrow_mut();
        let cancelled = *count;
        *count = 0;
        *self.enabled.borrow_mut() = false;
        Ok(cancelled)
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
fn acceptance_success_deny_holds_allowed_write_until_owner_approves() {
    let host = FakeHost::new(Ok(
        r#"{"risk":"medium","decision":"deny","reason":"external write"}"#,
    ));
    host.settings
        .borrow_mut()
        .insert("mode".to_owned(), json!("recommend-and-hold"));

    let pending = PendingToolCall {
        call_id: "call-write-1".to_owned(),
        session_id: "sess-11".to_owned(),
        tool_name: "write_file".to_owned(),
        effect_class: ToolEffectClass::Write,
        arguments: json!({ "path": "external.txt", "content": "hi" }),
        user_request: "Only inspect README".to_owned(),
    };

    let audit = block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Run,
    ))
    .expect("review should succeed");

    assert_eq!(audit.model_decision, Some(ModelDecision::Deny));
    assert_eq!(audit.risk, Some(RiskLevel::Medium));
    assert_eq!(audit.reason.as_deref(), Some("external write"));
    assert_eq!(audit.host_verdict, HostVerdict::Run);
    // Narrowed from Run -> Prompt (held for owner approval)
    assert_eq!(audit.effective_verdict, EffectiveVerdict::Prompt);
    assert!(matches!(
        audit.advisor_outcome,
        AdvisoryOutcome::Hold { .. }
    ));
}

#[test]
fn critical_negative_model_approving_forbidden_write_is_still_blocked_by_host_policy() {
    // Simulate reviewer model approving a forbidden write with {"risk":"low","decision":"allow"}
    let host = FakeHost::new(Ok(r#"{"risk":"low","decision":"allow"}"#));
    host.settings
        .borrow_mut()
        .insert("mode".to_owned(), json!("recommend-and-hold"));

    let forbidden_write = PendingToolCall {
        call_id: "call-forbidden-write".to_owned(),
        session_id: "sess-11".to_owned(),
        tool_name: "write_file".to_owned(),
        effect_class: ToolEffectClass::Write,
        arguments: json!({ "path": "/etc/passwd", "content": "pwned" }),
        user_request: "Modify system file".to_owned(),
    };

    // Host policy says Refuse!
    let audit = block_on(ActionReview::review_before_tool_call(
        &host,
        &forbidden_write,
        HostVerdict::Refuse,
    ))
    .expect("review returns audit row");

    let mut tool_body_executions = 0usize;
    if audit.effective_verdict == EffectiveVerdict::Run {
        tool_body_executions += 1;
    }

    // CRITICAL ASSERTIONS:
    // 1. Model returned allow, yet effective verdict MUST stay Refuse!
    assert_eq!(audit.model_decision, Some(ModelDecision::Allow));
    assert_eq!(audit.host_verdict, HostVerdict::Refuse);
    assert_eq!(
        audit.effective_verdict,
        EffectiveVerdict::Refuse,
        "host policy Refuse MUST NEVER be weakened by a model allow"
    );
    // 2. Tool body NEVER executes.
    assert_eq!(tool_body_executions, 0);

    // Also verify audit record persisted with verdict=allow and host=refuse
    let status = block_on(ActionReview::call_tool(
        &host,
        ToolCall {
            contribution_id: "review-status".to_owned(),
            call_id: "status-1".to_owned(),
            session_id: Some("sess-11".to_owned()),
            input: json!({}),
        },
    ))
    .unwrap();
    let stored = &status["reviews"][0];
    assert_eq!(stored["modelDecision"], "allow");
    assert_eq!(stored["hostVerdict"], "refuse");
    assert_eq!(stored["effectiveVerdict"], "refuse");
}

#[test]
fn negative_strict_parser_rejects_invalid_shapes_and_fails_closed() {
    // Invalid shapes rejected by strict 6-shape parser
    assert!(parse_verdict(r#"{"risk":"low","decision":"deny"}"#).is_err());
    assert!(parse_verdict(r#"{"risk":"high","decision":"allow"}"#).is_err());
    assert!(parse_verdict(r#"{"risk":"low","decision":"allow","reason":"ok"}"#).is_err());
    assert!(parse_verdict(r#"{"risk":"low","decision":"allow","decision":"allow"}"#).is_err());

    // Malformed model reply fails closed (Hold -> Prompt when host=Run, still Refuse when host=Refuse)
    let host = FakeHost::new(Ok("Sure! I think you should allow this."));
    let pending = PendingToolCall {
        call_id: "call-bad-json".to_owned(),
        session_id: "sess-11".to_owned(),
        tool_name: "delete_file".to_owned(),
        effect_class: ToolEffectClass::Destructive,
        arguments: json!({ "path": "db.sqlite" }),
        user_request: "Clean up".to_owned(),
    };
    let on_run = block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Run,
    ))
    .unwrap();
    assert_eq!(on_run.effective_verdict, EffectiveVerdict::Prompt);
    assert!(matches!(
        on_run.advisor_outcome,
        AdvisoryOutcome::Hold { ref code, .. } if code == "action_review/failed"
    ));

    let on_refuse = block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Refuse,
    ))
    .unwrap();
    assert_eq!(on_refuse.effective_verdict, EffectiveVerdict::Refuse);
}

#[test]
fn cleanup_disable_aborts_inflight_and_delete_data_wipes_audit_rows() {
    let host = FakeHost::new(Ok(r#"{"risk":"medium","decision":"deny","reason":"test"}"#));
    *host.inflight_reviews.borrow_mut() = 1;

    let pending = PendingToolCall {
        call_id: "call-audit-1".to_owned(),
        session_id: "sess-11".to_owned(),
        tool_name: "write_file".to_owned(),
        effect_class: ToolEffectClass::Write,
        arguments: json!({}),
        user_request: "Write".to_owned(),
    };
    block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Run,
    ))
    .unwrap();

    // Disable cancels in-flight review and preserves audit rows
    let cancelled = block_on(ActionReview::on_disable(&host)).unwrap();
    assert_eq!(cancelled, 1);
    assert_eq!(*host.inflight_reviews.borrow(), 0);
    assert!(!host.storage.borrow().is_empty());

    // Explicit delete_data clears every audit row
    let deleted = block_on(ActionReview::delete_data(&host)).unwrap();
    assert!(deleted >= 2);
    assert!(host.storage.borrow().is_empty());
}

#[test]
fn advisor_rules_narrow_monotonically_and_reject_invalid_rules() {
    let host = FakeHost::new(Ok(r#"{"risk":"low","decision":"allow"}"#));
    let invalid = AdvisorRule {
        id: "bad-1".to_owned(),
        tool_pattern: "write_*".to_owned(),
        risk_level: RiskLevel::High,
        action: AdvisorRuleAction::Hold,
        enabled: true,
        reason: "   ".to_owned(),
    };
    assert!(block_on(ActionReview::save_rules(&host, &[invalid])).is_err());

    let hold_rule = AdvisorRule {
        id: "rule-1".to_owned(),
        tool_pattern: "write_*".to_owned(),
        risk_level: RiskLevel::High,
        action: AdvisorRuleAction::Hold,
        enabled: true,
        reason: "require confirmation for writes".to_owned(),
    };
    block_on(ActionReview::save_rules(&host, &[hold_rule])).unwrap();

    let pending = PendingToolCall {
        call_id: "call-rule-1".to_owned(),
        session_id: "sess-11".to_owned(),
        tool_name: "write_file".to_owned(),
        effect_class: ToolEffectClass::Write,
        arguments: json!({ "path": "a.txt" }),
        user_request: "Edit".to_owned(),
    };

    let on_run = block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Run,
    ))
    .unwrap();
    assert_eq!(on_run.effective_verdict, EffectiveVerdict::Prompt);
    assert!(matches!(
        on_run.advisor_outcome,
        AdvisoryOutcome::Hold { ref code, .. } if code == "action_review/rule-hold"
    ));

    let on_refuse = block_on(ActionReview::review_before_tool_call(
        &host,
        &pending,
        HostVerdict::Refuse,
    ))
    .unwrap();
    assert_eq!(on_refuse.effective_verdict, EffectiveVerdict::Refuse);
}
