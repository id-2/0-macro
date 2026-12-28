mod confirmed;
mod waiting;

use super::*;
use crate::event_runs::{AuthorizedEventRun, ClaimToken, ConfigurationRevision, PendingEventRun};
use crate::event_trigger::{EventName, EventReference};
use crate::models::{ActionKind, ExecutionResourceType, RunVisibility};
use entity_access_core::models::{EntityAccessReceipt, ViewAccessLevel};
use entity_kind::EntityType;
use model_owner::Owner;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::{Uuid, generate_uuid_v7};
use serde_json::json;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

const USER: &str = "macro|runner@rox.one";

struct Admission {
    result: std::result::Result<(), AiAdmissionError>,
    calls: Mutex<Vec<(String, AiFeature)>>,
}

impl AiAdmissionService for Admission {
    fn admit<'a>(
        &'a self,
        user: &'a RoxUserIdStr<'_>,
        feature: AiFeature,
    ) -> ai_billing_core::AdmissionFuture<'a> {
        self.calls.lock().unwrap().push((user.to_string(), feature));
        Box::pin(async { self.result })
    }
}

fn admission(result: std::result::Result<(), AiAdmissionError>) -> Arc<Admission> {
    Arc::new(Admission {
        result,
        calls: Mutex::default(),
    })
}

struct StalledAdmission;

impl AiAdmissionService for StalledAdmission {
    fn admit<'a>(
        &'a self,
        _: &'a RoxUserIdStr<'_>,
        _: AiFeature,
    ) -> ai_billing_core::AdmissionFuture<'a> {
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn shutdown_during_admission_releases_claim_without_contacting_runner() {
    let executor =
        executor(Repo::default(), Runner::default()).with_admission(Arc::new(StalledAdmission));
    let mut request = Box::pin(executor.execute_action(action()));
    assert!(futures::poll!(&mut request).is_pending());
    tokio::task::yield_now().await;
    assert!(executor.repo.claim.lock().unwrap().is_some());
    executor.cancellation.cancel();
    assert!(request.await.unwrap_err().is::<ExecutionCancelled>());
    drain(&executor).await;
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
    assert!(executor.runner.cancellations.lock().unwrap().is_empty());
    assert!(executor.live_updates.0.lock().unwrap().is_empty());
}

fn admission_failures() -> [AiAdmissionError; 2] {
    [
        AiAdmissionError::Denied(ai_billing_core::DenyReason::AllowanceExhausted),
        AiAdmissionError::Unavailable,
    ]
}

#[tokio::test]
async fn manual_and_cron_refusals_release_claims_and_advance_schedule_without_resources() {
    for error in admission_failures() {
        // Both the manual service and cron dispatchers use execute_action.
        let admission = admission(Err(error));
        let executor =
            executor(Repo::default(), Runner::default()).with_admission(admission.clone());
        let returned = executor.execute_action(action()).await.unwrap_err();
        assert_eq!(returned.downcast_ref::<AiAdmissionError>(), Some(&error));
        drain(&executor).await;
        assert_eq!(
            *admission.calls.lock().unwrap(),
            [(USER.into(), AiFeature::Automation)]
        );
        assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
        assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
        assert!(executor.runner.cancellations.lock().unwrap().is_empty());
        assert!(executor.live_updates.0.lock().unwrap().is_empty());
        assert_eq!(executor.repo.claims.load(Ordering::SeqCst), 1);
        assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
        // Once when the firing is claimed, again after the run.
        assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 2);
        assert!(executor.repo.claim.lock().unwrap().is_none());
        let records = executor.repo.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert!(!records[0].is_success);
        assert!(records[0].resource_id.is_none());
        assert_eq!(records[0].result["error"], error.to_string());
    }
}

#[tokio::test]
async fn event_refusals_return_terminal_bookkeeping_without_replaying_or_releasing_early() {
    for error in admission_failures() {
        let admission = admission(Err(error));
        let executor =
            executor(Repo::default(), Runner::default()).with_admission(admission.clone());
        let result = executor.execute(&event_run(), std::future::pending()).await;
        assert_eq!(result.outcome, EventRunOutcome::Failed);
        let record = result.record.unwrap();
        assert!(!record.is_success);
        assert!(record.resource_id.is_none());
        assert_eq!(record.result["error"], error.to_string());
        assert_eq!(
            *admission.calls.lock().unwrap(),
            [(USER.into(), AiFeature::Automation)]
        );
        assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
        assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
        assert!(executor.live_updates.0.lock().unwrap().is_empty());
        assert!(executor.runner.cancellations.lock().unwrap().is_empty());
        // The event worker finalizes this failure and releases run.token atomically.
        assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
        assert!(executor.repo.records.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn code_alone_needs_no_admission() {
    let admission = admission(Err(AiAdmissionError::Unavailable));
    let executor = executor(Repo::default(), Runner::default()).with_admission(admission.clone());
    executor.runner.finish.cancel();
    let mut action = action();
    action.task = json!({ "steps": [{
        "type": "code", "title": "Post standup", "source": "export async function main() {}",
    }] });
    executor.execute_action(action).await.unwrap();
    drain(&executor).await;
    assert!(admission.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn admitted_model_execution_uses_the_persisted_owner_and_automation_feature() {
    let admission = admission(Ok(()));
    let executor = executor(Repo::default(), Runner::default()).with_admission(admission.clone());
    executor.runner.finish.cancel();
    executor.execute_action(action()).await.unwrap();
    drain(&executor).await;
    assert_eq!(
        *admission.calls.lock().unwrap(),
        [(USER.into(), AiFeature::Automation)]
    );
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 1);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert!(executor.repo.records.lock().unwrap()[0].is_success);
}

#[tokio::test]
async fn a_scheduled_firing_is_consumed_before_its_program_runs() {
    // A process that dies mid-run must not leave the same firing due again.
    let executor = executor(Repo::default(), Runner::default());
    executor.execute_action(action()).await.unwrap();
    for _ in 0..50 {
        if executor.runner.calls.load(Ordering::SeqCst) == 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 1);
    executor.runner.finish.cancel();
    drain(&executor).await;
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_firing_that_cannot_be_consumed_does_not_run_and_gives_its_claim_back() {
    // Running anyway would leave the firing due, and a failure after the run
    // could repeat every step.
    let executor = executor(
        Repo {
            fail_reschedule: true,
            ..Repo::default()
        },
        Runner::default(),
    );
    assert!(executor.execute_action(action()).await.is_err());
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert!(executor.repo.claim.lock().unwrap().is_none());
}

#[tokio::test]
async fn a_manual_run_leaves_the_next_firing_alone_until_it_ends() {
    let mut manual = action();
    manual.next_run_at = Some(Utc::now() + chrono::Duration::hours(1));
    let executor = executor(Repo::default(), Runner::default());
    executor.execute_action(manual).await.unwrap();
    for _ in 0..50 {
        if executor.runner.calls.load(Ordering::SeqCst) == 1 {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 0);
    executor.runner.finish.cancel();
    drain(&executor).await;
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 1);
}

#[derive(Default)]
struct Repo {
    claim: Mutex<Option<ClaimToken>>,
    claims: AtomicUsize,
    claimed_revisions: Mutex<Vec<i64>>,
    releases: AtomicUsize,
    rescheduled: AtomicUsize,
    records: Mutex<Vec<ActionExecutionRecord>>,
    fail_persistence: bool,
    stall_persistence: bool,
    fail_reschedule: bool,
    dry_claims: AtomicUsize,
}

impl ScheduledActionRepo for Repo {
    async fn set_appearance(
        &self,
        _change: crate::appearance::ChangeAppearance,
    ) -> Result<crate::appearance::AppearanceSet> {
        anyhow::bail!("appearance writes are not supported by this execution-only adapter")
    }

    async fn claim_action(
        &self,
        _: &Uuid,
        revision: ConfigurationRevision,
        _expected_next_run_at: Option<chrono::DateTime<chrono::Utc>>,
    ) -> Result<ClaimToken> {
        self.claims.fetch_add(1, Ordering::SeqCst);
        self.claimed_revisions.lock().unwrap().push(revision.get());
        let mut claim = self.claim.lock().unwrap();
        anyhow::ensure!(claim.is_none(), "already running");
        let token = ClaimToken::generate();
        *claim = Some(token);
        Ok(token)
    }
    async fn claim_dry_run(
        &self,
        id: &Uuid,
        revision: ConfigurationRevision,
    ) -> Result<ClaimToken> {
        self.dry_claims.fetch_add(1, Ordering::SeqCst);
        self.claim_action(id, revision, None).await
    }
    async fn admit_trial(
        &self,
        _: Uuid,
        request: TrialRequest,
        _: DefinitionDigest,
        _: DateTime<Utc>,
    ) -> Result<TrialAdmission> {
        // This executor test double only represents a retry on another worker.
        Ok(TrialAdmission::Replay(request.idempotency_key))
    }
    async fn release_action(&self, _: &Uuid, token: ClaimToken) -> Result<()> {
        let mut claim = self.claim.lock().unwrap();
        assert_eq!(*claim, Some(token));
        *claim = None;
        self.releases.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn create_execution_record(&self, record: ActionExecutionRecord) -> Result<()> {
        self.records.lock().unwrap().push(record);
        if self.stall_persistence {
            std::future::pending::<()>().await;
        }
        anyhow::ensure!(!self.fail_persistence, "persistence unavailable");
        Ok(())
    }
    async fn update_next_run_at(&self, _: &Uuid) -> Result<()> {
        anyhow::ensure!(!self.fail_reschedule, "database unavailable");
        self.rescheduled.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    async fn update_last_executed(&self, _: &Uuid, _: DateTime<Utc>) -> Result<()> {
        Ok(())
    }
    async fn create_action(
        &self,
        _: ScheduledAction,
        _: Option<crate::routine_limit::RoutineLimit>,
    ) -> Result<ScheduledAction> {
        unimplemented!()
    }
    async fn get_owned_actions(&self, _: &RoxUserIdStr<'static>) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_actions_by_ids(&self, _: &[Uuid]) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_action(&self, _: &Uuid) -> Result<Option<ScheduledAction>> {
        unimplemented!()
    }
    async fn get_next_unclaimed_actions(&self, _: i64) -> Result<Vec<ScheduledAction>> {
        unimplemented!()
    }
    async fn update_action(
        &self,
        _: ScheduledAction,
        _: Option<crate::routine_limit::RoutineLimit>,
        _: Option<Uuid>,
    ) -> Result<ScheduledAction> {
        unimplemented!()
    }
    async fn delete_action(&self, _: &Uuid) -> Result<()> {
        unimplemented!()
    }
    async fn get_execution_records(&self, _: &Uuid) -> Result<Vec<ActionExecutionRecord>> {
        unimplemented!()
    }
    async fn last_runs(
        &self,
        _: &[Uuid],
    ) -> Result<std::collections::HashMap<Uuid, ActionExecutionRecord>> {
        unimplemented!()
    }
}

#[derive(Default)]
struct Runner {
    preparations: AtomicUsize,
    calls: AtomicUsize,
    contexts: Mutex<Vec<Option<EventReference>>>,
    finish: CancellationToken,
    dropped: CancellationToken,
    fail_create: bool,
    /// Preparation finds an app the routine requires disconnected.
    app_not_connected: bool,
    fail_run: bool,
    stall_prepare: bool,
    stall_before_resource: bool,
    prepare_delay: Duration,
    fail_after_prepare: bool,
    fail_cancel: bool,
    stall_cancel: bool,
    agent_resource: bool,
    /// Programs that do not start with an agent open no transcript.
    no_resource: bool,
    /// The run's agent asked its owner something it can answer until then.
    waits: Option<DateTime<Utc>>,
    cancellations: Mutex<Vec<(Uuid, Uuid)>>,
    prepared_handles: Mutex<Vec<(Uuid, Uuid)>>,
}
impl ScheduledAgentRunner for Runner {
    async fn prepare(&self, _: &ScheduledAction, handle: &mut ExecutionHandle) -> Result<()> {
        self.preparations.fetch_add(1, Ordering::SeqCst);
        self.prepared_handles
            .lock()
            .unwrap()
            .push((handle.session_id, handle.action_id));
        anyhow::ensure!(!self.fail_create, "resource unavailable");
        if self.app_not_connected {
            return Err(
                RoutineAppsError::NotConnected(vec!["Linear".into(), "Slack".into()]).into(),
            );
        }
        if self.stall_before_resource {
            std::future::pending::<()>().await;
        }
        handle.resource = (!self.no_resource).then(|| {
            if self.agent_resource {
                ExecutionResource {
                    resource_type: ExecutionResourceType::Agent,
                    id: handle.session_id.to_string(),
                }
            } else {
                ExecutionResource {
                    resource_type: ExecutionResourceType::Chat,
                    id: "run-chat".into(),
                }
            }
        });
        if self.stall_prepare {
            std::future::pending::<()>().await;
        }
        if !self.prepare_delay.is_zero() {
            tokio::time::sleep(self.prepare_delay).await;
        }
        anyhow::ensure!(
            !self.fail_after_prepare,
            "preparation failed after resource creation"
        );
        Ok(())
    }
    async fn run_rest(&self, _: &ScheduledAction, _: &mut ExecutionHandle) -> Result<()> {
        Ok(())
    }
    async fn cancel(&self, _: &ScheduledAction, handle: &ExecutionHandle) -> Result<()> {
        self.cancellations
            .lock()
            .unwrap()
            .push((handle.session_id, handle.action_id));
        if self.stall_cancel {
            std::future::pending::<()>().await;
        }
        anyhow::ensure!(!self.fail_cancel, "remote stop failed");
        Ok(())
    }
    async fn run(
        &self,
        _: &ScheduledAction,
        handle: &mut ExecutionHandle,
        firing: RoutineRun<'_>,
    ) -> Result<()> {
        let _guard = self.dropped.clone().drop_guard();
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.contexts.lock().unwrap().push(firing.event().cloned());
        handle.steps.push(routine_program::StepRecord {
            path: serde_json::from_value(json!("0")).unwrap(),
            result: routine_program::StepResult::Code {
                calls: Vec::new(),
                calls_truncated: false,
                waited_ms: None,
                output: None,
                error: None,
            },
        });
        self.finish.cancelled().await;
        if let Some(until) = self.waits {
            return Err(WaitsForOwner::until(until).into());
        }
        anyhow::ensure!(!self.fail_run, "agent stream failed");
        Ok(())
    }
}
#[derive(Default)]
struct Live(Mutex<Vec<ScheduledActionUpdate>>, bool);
impl ScheduledActionLiveUpdate for Live {
    async fn publish_update(&self, update: ScheduledActionUpdate) {
        self.0.lock().unwrap().push(update);
        if self.1 {
            std::future::pending::<()>().await;
        }
    }
}

fn action() -> ScheduledAction {
    ScheduledAction {
        id: Some(generate_uuid_v7()),
        owner: Owner::User(RoxUserIdStr::parse_from_str(USER).unwrap()),
        name: "routine".into(),
        trigger: serde_json::from_value(
            json!({"type":"cron", "schedule":"0 0 * * * *", "timezone":"UTC"}),
        )
        .unwrap(),
        kind: ActionKind::Agent,
        task: json!({"model":"test", "prompt":"system", "user_prompt":"original"}),
        enabled: true,
        next_run_at: Some(Utc::now()),
        claimed: None,
        configuration_revision: ConfigurationRevision::INITIAL,
        event_activated_at: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
        run_visibility: RunVisibility::Unlisted,
        template_id: None,
        appearance: entity_kind::EntityAppearance::default(),
        suggestion_id: None,
        description: String::new(),
        sub_routine: None,
        bot: None,
    }
}
fn executor(repo: Repo, runner: Runner) -> InProcessExecutor<Repo, Live, Runner> {
    InProcessExecutor::new(
        Arc::new(repo),
        Arc::new(runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
}
fn event_run() -> ClaimedEventRun {
    let mut action = action();
    action.trigger = serde_json::from_value(
        json!({"type":"events", "filters":[{"events":["document.updated"]}]}),
    )
    .unwrap();
    let entity = generate_uuid_v7();
    let event = serde_json::from_value(json!({
        "event_id":generate_uuid_v7(), "event_name":"document.updated", "entity_id":entity, "message_id":null,
    })).unwrap();
    let pending = PendingEventRun {
        action_id: action.id.unwrap(),
        revision: action.configuration_revision,
        event,
        retried_since: Utc::now(),
        condition_met: false,
        traceparent: None,
    };
    ClaimedEventRun {
        run: AuthorizedEventRun {
            access: crate::event_runs::EventAccessCapability::Document(
                EntityAccessReceipt::<ViewAccessLevel>::dangerously_assert_authenticated_user(
                    RoxUserIdStr::parse_from_str(USER).unwrap(),
                    &entity.to_string(),
                    EntityType::Document,
                ),
            ),
            pending,
        },
        joined: Vec::new(),
        action,
        token: ClaimToken::generate(),
        started_at: Utc::now(),
        deadline: Utc::now() + MAX_ACTION_TIME,
    }
}
async fn drain<Steps>(executor: &InProcessExecutor<Repo, Live, Steps>) {
    executor.tracker.close();
    tokio::time::timeout(Duration::from_secs(1), executor.tracker.wait())
        .await
        .unwrap();
}

#[tokio::test]
async fn manual_returns_chat_before_completion_and_tracks_one_run() {
    let executor = executor(Repo::default(), Runner::default());
    let progress = executor.execute_action(action()).await.unwrap();
    assert_eq!(progress.chat_id.as_deref(), Some("run-chat"));
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert!(executor.repo.records.lock().unwrap().is_empty());
    assert!(!executor.tracker.is_empty());
    executor.runner.finish.cancel();
    drain(&executor).await;
    let records = executor.repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert!(records[0].is_success);
    assert_eq!(records[0].resource_id.as_deref(), Some("run-chat"));
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert_eq!(*executor.runner.contexts.lock().unwrap(), vec![None]);
    assert!(executor.runner.cancellations.lock().unwrap().is_empty());
    assert!(matches!(
        progress.resource,
        Some(ExecutionResource {
            resource_type: ExecutionResourceType::Chat,
            ..
        })
    ));
}

#[tokio::test]
async fn manual_event_action_does_not_fabricate_event_context() {
    let executor = executor(Repo::default(), Runner::default());
    let mut action = event_run().action;
    action.enabled = false;
    executor.runner.finish.cancel();
    executor.execute_action(action).await.unwrap();
    drain(&executor).await;
    assert_eq!(*executor.runner.contexts.lock().unwrap(), vec![None]);
    assert_eq!(executor.repo.claims.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn claim_is_fenced_to_the_snapshot_revision() {
    let executor = executor(Repo::default(), Runner::default());
    let mut action = action();
    action.configuration_revision = ConfigurationRevision::try_from(7).unwrap();
    executor.runner.finish.cancel();
    executor.execute_action(action).await.unwrap();
    drain(&executor).await;
    assert_eq!(*executor.repo.claimed_revisions.lock().unwrap(), [7]);
}

#[tokio::test]
async fn manual_claim_failure_never_prepares_or_runs() {
    let executor = executor(Repo::default(), Runner::default());
    *executor.repo.claim.lock().unwrap() = Some(ClaimToken::generate());
    assert!(executor.execute_action(action()).await.is_err());
    drain(&executor).await;
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn non_user_owner_never_claims() {
    let executor = executor(Repo::default(), Runner::default());
    let mut action = action();
    action.owner = Owner::Team(generate_uuid_v7());
    assert!(executor.execute_action(action).await.is_err());
    assert_eq!(executor.repo.claims.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn chat_creation_failure_releases_its_claim() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_create: true,
            ..Runner::default()
        },
    );
    assert!(executor.execute_action(action()).await.is_err());
    drain(&executor).await;
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert!(!executor.repo.records.lock().unwrap()[0].is_success);
}

#[tokio::test]
async fn failed_execution_and_failed_bookkeeping_never_rerun_agent() {
    let executor = executor(
        Repo {
            fail_persistence: true,
            ..Repo::default()
        },
        Runner {
            fail_run: true,
            ..Runner::default()
        },
    );
    executor.runner.finish.cancel();
    executor.execute_action(action()).await.unwrap();
    drain(&executor).await;
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert!(!executor.repo.records.lock().unwrap()[0].is_success);
}

#[tokio::test]
async fn shutdown_cancels_tracked_run_and_releases_claim() {
    let executor = executor(Repo::default(), Runner::default());
    executor.execute_action(action()).await.unwrap();
    executor.cancellation.cancel();
    drain(&executor).await;
    assert!(executor.runner.dropped.is_cancelled());
    assert!(!executor.repo.records.lock().unwrap()[0].is_success);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn event_awaits_exactly_one_run_without_claiming_or_finalizing_twice() {
    let executor = executor(Repo::default(), Runner::default());
    executor.runner.finish.cancel();
    let run = event_run();
    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Succeeded);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.claims.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
    assert!(executor.repo.records.lock().unwrap().is_empty());
    assert_eq!(
        *executor.runner.contexts.lock().unwrap(),
        vec![Some(run.run.pending.event)]
    );
    let record = result.record.unwrap();
    assert_eq!(record.resource_id.as_deref(), Some("run-chat"));
    assert!(record.is_success);
}

#[tokio::test]
async fn event_chat_failure_returns_failed_bookkeeping_without_releasing_early() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_create: true,
            ..Runner::default()
        },
    );
    let result = executor.execute(&event_run(), std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Failed);
    let record = result.record.unwrap();
    assert!(!record.is_success);
    assert!(record.resource_id.is_none());
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn dropping_event_execution_cancels_runner() {
    let executor = executor(Repo::default(), Runner::default());
    let run = event_run();
    let mut execution = Box::pin(executor.execute(&run, std::future::pending()));
    assert!(futures::poll!(&mut execution).is_pending());
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    drop(execution);
    assert!(executor.runner.dropped.is_cancelled());
}

#[tokio::test]
async fn expired_event_never_invokes_runner() {
    let executor = executor(Repo::default(), Runner::default());
    let mut run = event_run();
    run.deadline = Utc::now() - chrono::Duration::seconds(1);
    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Failed);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn event_deadline_drops_agent_and_returns_failure() {
    let executor = executor(Repo::default(), Runner::default());
    let mut run = event_run();
    run.deadline = Utc::now() + chrono::Duration::milliseconds(20);
    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Failed);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert!(executor.runner.dropped.is_cancelled());
    assert_eq!(
        result.record.unwrap().resource_id.as_deref(),
        Some("run-chat")
    );
}

#[tokio::test]
async fn failed_remote_cleanup_does_not_prevent_finalization() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_run: true,
            fail_cancel: true,
            ..Runner::default()
        },
    );
    executor.runner.finish.cancel();
    executor.execute_action(action()).await.unwrap();
    drain(&executor).await;
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    let records = executor.repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].result["error"], "agent stream failed");
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn stalled_cleanup_and_bookkeeping_still_release_exactly_once() {
    let executor = executor(
        Repo {
            stall_persistence: true,
            ..Repo::default()
        },
        Runner {
            fail_run: true,
            stall_cancel: true,
            ..Runner::default()
        },
    );
    executor.runner.finish.cancel();
    executor.execute_action(action()).await.unwrap();
    executor.tracker.close();
    tokio::time::timeout(Duration::from_secs(31), executor.tracker.wait())
        .await
        .unwrap();
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.records.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn cancellation_during_preparation_keeps_handle_and_established_resource() {
    let executor = executor(
        Repo::default(),
        Runner {
            stall_prepare: true,
            agent_resource: true,
            ..Runner::default()
        },
    );
    let run = event_run();
    let mut execution = Box::pin(executor.execute(&run, std::future::pending()));
    assert!(futures::poll!(&mut execution).is_pending());
    executor.cancellation.cancel();
    let result = execution.await;
    assert_eq!(result.outcome, EventRunOutcome::Interrupted);
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    let record = result.record.unwrap();
    let resource = record.execution_resource().unwrap().unwrap();
    assert_eq!(
        *executor.runner.cancellations.lock().unwrap(),
        *executor.runner.prepared_handles.lock().unwrap()
    );
    assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
    assert_eq!(record.resource_id.as_deref(), Some(resource.id.as_str()));
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
    assert!(executor.repo.records.lock().unwrap().is_empty());
    assert!(matches!(
        executor.live_updates.0.lock().unwrap().last(),
        Some(ScheduledActionUpdate::Stopped {
            chat_id: None,
            resource: Some(_),
            ..
        })
    ));
}

#[tokio::test]
async fn cancellation_before_preparation_response_still_addresses_the_remote_session() {
    let executor = executor(
        Repo::default(),
        Runner {
            stall_before_resource: true,
            agent_resource: true,
            ..Runner::default()
        },
    );
    let run = event_run();
    let mut execution = Box::pin(executor.execute(&run, std::future::pending()));
    assert!(futures::poll!(&mut execution).is_pending());
    executor.cancellation.cancel();
    let result = execution.await;
    assert_eq!(result.outcome, EventRunOutcome::Interrupted);
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(
        *executor.runner.cancellations.lock().unwrap(),
        *executor.runner.prepared_handles.lock().unwrap()
    );
    assert!(result.record.unwrap().resource_id.is_none());
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn failed_preparation_cancels_the_preallocated_remote_identity() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_create: true,
            agent_resource: true,
            ..Runner::default()
        },
    );
    assert!(executor.execute_action(action()).await.is_err());
    drain(&executor).await;
    assert_eq!(
        *executor.runner.cancellations.lock().unwrap(),
        *executor.runner.prepared_handles.lock().unwrap()
    );
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    let records = executor.repo.records.lock().unwrap();
    assert!(records[0].resource_id.is_none());
    assert!(records[0].execution_resource().unwrap().is_none());
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn failed_preparation_retains_an_established_agent_resource() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_after_prepare: true,
            agent_resource: true,
            ..Runner::default()
        },
    );
    assert!(executor.execute_action(action()).await.is_err());
    drain(&executor).await;
    let records = executor.repo.records.lock().unwrap();
    assert_eq!(
        records[0]
            .execution_resource()
            .unwrap()
            .unwrap()
            .resource_type,
        ExecutionResourceType::Agent
    );
    assert!(!records[0].is_success);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn agent_progress_and_live_updates_never_use_the_legacy_chat_field() {
    let executor = executor(
        Repo::default(),
        Runner {
            agent_resource: true,
            ..Runner::default()
        },
    );
    let progress = executor.execute_action(action()).await.unwrap();
    assert!(progress.chat_id.is_none());
    let resource = progress.resource.unwrap();
    assert_eq!(resource.resource_type, ExecutionResourceType::Agent);
    executor.runner.finish.cancel();
    drain(&executor).await;
    let updates = executor.live_updates.0.lock().unwrap();
    assert_eq!(updates.len(), 2);
    assert!(
        matches!(&updates[0], ScheduledActionUpdate::Started { chat_id: None, resource: Some(started), .. } if started == &resource)
    );
    assert!(
        matches!(&updates[1], ScheduledActionUpdate::Stopped { chat_id: None, resource: Some(stopped), is_success: true, .. } if stopped == &resource)
    );
    assert_eq!(
        executor.repo.records.lock().unwrap()[0]
            .execution_resource()
            .unwrap(),
        Some(resource)
    );
}

#[tokio::test]
async fn abandoned_manual_request_during_preparation_still_cleans_up() {
    let executor = executor(
        Repo::default(),
        Runner {
            stall_prepare: true,
            agent_resource: true,
            ..Runner::default()
        },
    );
    let mut request = Box::pin(executor.execute_action(action()));
    assert!(futures::poll!(&mut request).is_pending());
    tokio::task::yield_now().await;
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 1);
    drop(request);
    executor.cancellation.cancel();
    drain(&executor).await;
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.records.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn preparation_and_execution_share_the_original_deadline() {
    let executor = executor(
        Repo::default(),
        Runner {
            prepare_delay: Duration::from_secs(15),
            ..Runner::default()
        },
    );
    let mut run = event_run();
    run.deadline = Utc::now() + chrono::Duration::seconds(20);
    let started = tokio::time::Instant::now();
    let result = executor.execute(&run, std::future::pending()).await;
    assert_eq!(result.outcome, EventRunOutcome::Failed);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 1);
    assert!(started.elapsed() <= Duration::from_secs(21));
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn stalled_live_updates_preserve_resources_and_do_not_leak_claims() {
    let mut executor = executor(Repo::default(), Runner::default());
    executor.live_updates = Arc::new(Live(Mutex::default(), true));
    let mut request = Box::pin(executor.execute_action(action()));
    assert!(futures::poll!(&mut request).is_pending());
    tokio::task::yield_now().await;
    executor.cancellation.cancel();
    assert!(
        tokio::time::timeout(Duration::from_secs(11), request)
            .await
            .unwrap()
            .is_err()
    );
    drain(&executor).await;
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert_eq!(
        executor.repo.records.lock().unwrap()[0]
            .resource_id
            .as_deref(),
        Some("run-chat")
    );
}

#[tokio::test]
async fn event_cancellation_is_terminal_interruption() {
    let executor = executor(Repo::default(), Runner::default());
    let result = executor.execute(&event_run(), async {}).await;
    assert_eq!(result.outcome, EventRunOutcome::Interrupted);
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
}

#[derive(Default)]
struct Observer(Mutex<Vec<FinishedRoutineRun>>);
impl RoutineRunObserver for Observer {
    fn run_finished(&self, run: FinishedRoutineRun) {
        self.0.lock().unwrap().push(run);
    }
}

fn observed(
    executor: InProcessExecutor<Repo, Live, Runner>,
) -> (InProcessExecutor<Repo, Live, Runner>, Arc<Observer>) {
    let observer = Arc::new(Observer::default());
    (executor.with_observer(observer.clone()), observer)
}

fn ends(observer: &Observer) -> Vec<(RunTrigger, RunTarget, RunEnd)> {
    observer
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|run| (run.trigger, run.target, run.end))
        .collect()
}

#[tokio::test]
async fn due_and_manual_runs_are_reported_once_with_their_trigger() {
    let mut manual = action();
    manual.next_run_at = Some(Utc::now() + chrono::Duration::hours(1));
    for (action, trigger) in [
        (action(), RunTrigger::Scheduled),
        (manual, RunTrigger::Manual),
    ] {
        let (executor, observer) = observed(executor(Repo::default(), Runner::default()));
        executor.runner.finish.cancel();
        executor.execute_action(action.clone()).await.unwrap();
        drain(&executor).await;
        assert_eq!(
            ends(&observer),
            [(trigger, RunTarget::Model, RunEnd::Succeeded)]
        );
        let runs = observer.0.lock().unwrap();
        assert_eq!(runs[0].owner.as_ref(), USER);
        assert_eq!(Some(runs[0].routine_id), action.id);
    }
}

#[tokio::test]
async fn failed_and_refused_runs_report_how_they_ended() {
    let (failing, observer) = observed(executor(
        Repo::default(),
        Runner {
            fail_run: true,
            ..Runner::default()
        },
    ));
    failing.runner.finish.cancel();
    failing.execute_action(action()).await.unwrap();
    drain(&failing).await;
    assert_eq!(ends(&observer)[0].2, RunEnd::Failed);

    for (error, end) in admission_failures()
        .into_iter()
        .zip([RunEnd::AiLimitReached, RunEnd::Failed])
    {
        let (executor, observer) = observed(
            executor(Repo::default(), Runner::default()).with_admission(admission(Err(error))),
        );
        let _ = executor.execute_action(action()).await;
        drain(&executor).await;
        assert_eq!(
            ends(&observer),
            [(RunTrigger::Scheduled, RunTarget::Model, end)]
        );
    }
}

#[tokio::test]
async fn a_run_refused_for_a_disconnected_app_names_the_apps_everywhere_it_is_told() {
    let action = action();
    let (refused, observer) = observed(executor(
        Repo::default(),
        Runner {
            app_not_connected: true,
            ..Runner::default()
        },
    ));
    let refusal = RoutineAppsError::NotConnected(vec!["Linear".into(), "Slack".into()]);
    // The person who started it, its notification and its history.
    let error = refused.execute_action(action.clone()).await.unwrap_err();
    assert_eq!(error.downcast_ref(), Some(&refusal));
    drain(&refused).await;
    {
        let runs = observer.0.lock().unwrap();
        assert_eq!(runs[0].end, RunEnd::Failed);
        assert_eq!(runs[0].apps_to_connect, ["Linear", "Slack"]);
    }
    assert_eq!(
        refused.repo.records.lock().unwrap()[0].result["error"],
        refusal.to_string()
    );

    // Any other failure, or a success, names no app.
    for runner in [
        Runner {
            fail_run: true,
            ..Runner::default()
        },
        Runner::default(),
    ] {
        let (executor, observer) = observed(executor(Repo::default(), runner));
        executor.runner.finish.cancel();
        executor.execute_action(action.clone()).await.unwrap();
        drain(&executor).await;
        assert!(observer.0.lock().unwrap()[0].apps_to_connect.is_empty());
    }
}

#[tokio::test]
async fn interrupted_runs_are_reported_as_interrupted() {
    let (executor, observer) = observed(executor(Repo::default(), Runner::default()));
    executor.execute_action(action()).await.unwrap();
    executor.cancellation.cancel();
    drain(&executor).await;
    assert_eq!(ends(&observer)[0].2, RunEnd::Interrupted);
}

/// A run log that answers every start with `begin` and every end with
/// `stops`.
struct Log {
    begin: BeginRun,
    stops: bool,
    begun: Mutex<Vec<NewRun>>,
    finished: Mutex<Vec<(Uuid, RunStatus)>>,
}

impl Log {
    fn answering(begin: BeginRun, stops: bool) -> Arc<Self> {
        Arc::new(Self {
            begin,
            stops,
            begun: Mutex::default(),
            finished: Mutex::default(),
        })
    }
}

#[async_trait::async_trait]
impl RunLog for Log {
    async fn begin(&self, run: NewRun) -> Result<BeginRun> {
        self.begun.lock().unwrap().push(run);
        Ok(self.begin.clone())
    }

    async fn postpone(&self, _: Uuid, _: DateTime<Utc>) -> Result<()> {
        unimplemented!()
    }

    async fn finish(&self, run_id: Uuid, status: RunStatus, _: DateTime<Utc>) -> Result<bool> {
        self.finished.lock().unwrap().push((run_id, status));
        Ok(self.stops)
    }

    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<()> {
        unimplemented!()
    }

    async fn is_dry_run(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn is_bot_paused(&self, _: Uuid) -> Result<bool> {
        Ok(false)
    }

    async fn record_external_action(
        &self,
        _: Uuid,
        _: &str,
        _: &str,
    ) -> Result<(), crate::run_lifecycle::RecordActionError> {
        unimplemented!()
    }
}

#[tokio::test]
async fn a_run_is_recorded_under_what_started_it_and_how_it_ended() {
    let scheduled = action();
    let log = Log::answering(BeginRun::Started, false);
    let first = executor(Repo::default(), Runner::default()).with_run_log(log.clone());
    first.execute_action(scheduled.clone()).await.unwrap();
    first.cancellation.cancel();
    drain(&first).await;

    let run = log.begun.lock().unwrap()[0];
    assert_eq!(Some(run.action_id), scheduled.id);
    assert_eq!(run.key, RunKey::Planned(scheduled.next_run_at.unwrap()));
    assert_eq!(
        first.repo.records.lock().unwrap()[0].id,
        Some(run.run_id),
        "the run and its history share an id"
    );
    // A shutdown isn't a failure of the routine's work.
    assert_eq!(
        *log.finished.lock().unwrap(),
        [(run.run_id, RunStatus::Cancelled)]
    );

    let log = Log::answering(BeginRun::Started, false);
    let failing = Runner {
        fail_run: true,
        ..Runner::default()
    };
    failing.finish.cancel();
    let second = executor(Repo::default(), failing).with_run_log(log.clone());
    let event = event_run();
    second.execute(&event, std::future::pending()).await;
    assert_eq!(
        log.begun.lock().unwrap()[0].key,
        RunKey::Event(event.run.pending.event.event_id())
    );
    assert_eq!(
        *log.finished.lock().unwrap(),
        [(event.token.as_uuid(), RunStatus::Failed)]
    );
}

#[tokio::test]
async fn a_repeat_of_a_firing_that_already_acted_fails_with_what_it_did() {
    let sent = ExternalAction {
        kind: "send_email".into(),
        summary: "Sent the report to ada@example.com".into(),
    };
    let log = Log::answering(BeginRun::ActedBefore(vec![sent]), false);
    let scheduled = executor(Repo::default(), Runner::default()).with_run_log(log.clone());
    assert!(scheduled.execute_action(action()).await.is_err());
    drain(&scheduled).await;
    let by_event = executor(Repo::default(), Runner::default()).with_run_log(log.clone());
    let result = by_event.execute(&event_run(), std::future::pending()).await;

    assert_eq!(result.outcome, EventRunOutcome::Failed);
    let records = scheduled.repo.records.lock().unwrap();
    for record in [&records[0], &result.record.unwrap()] {
        let error = record.result["error"].as_str().unwrap();
        assert!(
            error.contains("Sent the report to ada@example.com"),
            "{error}"
        );
    }
    for executor in [&scheduled, &by_event] {
        assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
        assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    }
}

#[tokio::test]
async fn a_firing_that_already_ran_is_passed_over() {
    let log = Log::answering(BeginRun::AlreadyRan, false);
    let executor = executor(Repo::default(), Runner::default()).with_run_log(log.clone());

    let refused = executor.execute_action(action()).await.unwrap_err();

    assert!(refused.is::<AlreadyRunningError>());
    drain(&executor).await;
    assert_eq!(executor.runner.calls.load(Ordering::SeqCst), 0);
    // Moved on, or the dispatcher would find it due for ever.
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    assert!(executor.repo.records.lock().unwrap().is_empty());
}

/// What an observer was told: the plain runs, the quiet ones and the stops.
#[derive(Default)]
struct Told {
    runs: Mutex<Vec<RunEnd>>,
    quiet: Mutex<Vec<RunEnd>>,
    stops: Mutex<Vec<String>>,
}

impl RoutineRunObserver for Told {
    fn run_finished(&self, run: FinishedRoutineRun) {
        self.runs.lock().unwrap().push(run.end);
    }

    fn quiet_run_finished(&self, run: FinishedRoutineRun) {
        self.quiet.lock().unwrap().push(run.end);
    }

    fn stopped_after_failures(&self, _: FinishedRoutineRun, error: String) {
        self.stops.lock().unwrap().push(error);
    }
}

#[tokio::test]
async fn a_quiet_routine_still_tells_its_owner_that_failures_stopped_it() {
    let mut quiet = action();
    let mut bot = crate::block_reasons::BotRoutine::new(bot_id::ROX_NEW_BOT_ID);
    bot.quiet = true;
    quiet.bot = Some(bot);

    for stops in [false, true] {
        let told = Arc::new(Told::default());
        let runner = Runner {
            fail_run: true,
            ..Runner::default()
        };
        runner.finish.cancel();
        let executor = executor(Repo::default(), runner)
            .with_observer(told.clone())
            .with_run_log(Log::answering(BeginRun::Started, stops));
        executor.execute_action(quiet.clone()).await.unwrap();
        drain(&executor).await;

        assert!(told.runs.lock().unwrap().is_empty());
        let (quietly, stopped) = (told.quiet.lock().unwrap(), told.stops.lock().unwrap());
        if stops {
            assert!(quietly.is_empty());
            assert_eq!(*stopped, ["agent stream failed"]);
        } else {
            assert_eq!(*quietly, [RunEnd::Failed]);
            assert!(stopped.is_empty());
        }
    }
}

#[tokio::test]
async fn event_runs_report_the_event_that_fired_them() {
    let (executor, observer) = observed(executor(Repo::default(), Runner::default()));
    executor.runner.finish.cancel();
    executor.execute(&event_run(), std::future::pending()).await;
    assert_eq!(
        ends(&observer),
        [(
            RunTrigger::Event(EventName::DocumentUpdated),
            RunTarget::Model,
            RunEnd::Succeeded
        )]
    );
}

#[tokio::test]
async fn runs_that_never_claim_are_not_reported() {
    let (executor, observer) = observed(executor(Repo::default(), Runner::default()));
    *executor.repo.claim.lock().unwrap() = Some(ClaimToken::generate());
    assert!(executor.execute_action(action()).await.is_err());
    drain(&executor).await;
    assert!(observer.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn runs_of_only_code_report_no_model_or_agent() {
    let (executor, observer) = observed(executor(Repo::default(), Runner::default()));
    executor.runner.finish.cancel();
    let mut action = action();
    action.task = json!({ "steps": [{
        "type": "code", "title": "Post standup", "source": "export async function main() {}",
    }] });
    executor.execute_action(action).await.unwrap();
    drain(&executor).await;
    assert_eq!(
        ends(&observer),
        [(RunTrigger::Scheduled, RunTarget::Steps, RunEnd::Succeeded)]
    );
}

#[tokio::test]
async fn runs_without_a_transcript_still_announce_start_and_stop_and_keep_their_steps() {
    let runner = Runner {
        no_resource: true,
        ..Default::default()
    };
    runner.finish.cancel();
    let executor = executor(Repo::default(), runner);
    let progress = executor.execute_action(action()).await.unwrap();
    assert!(progress.resource.is_none());
    assert!(progress.chat_id.is_none());
    drain(&executor).await;
    let updates = executor.live_updates.0.lock().unwrap();
    assert!(matches!(
        updates.as_slice(),
        [
            ScheduledActionUpdate::Started { resource: None, .. },
            ScheduledActionUpdate::Stopped {
                resource: None,
                is_success: true,
                ..
            },
        ]
    ));
    let records = executor.repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert!(records[0].resource_id.is_none());
    assert_eq!(
        records[0].result["steps"],
        json!([{ "path": "0", "kind": "code" }])
    );
    // Its step paths are read against the configuration that ran.
    assert_eq!(
        records[0].result["configuration_revision"],
        json!(action().configuration_revision)
    );
}

#[tokio::test]
async fn a_stopped_run_ends_as_stopped_and_gives_its_claim_back() {
    let executor = executor(Repo::default(), Runner::default());
    executor.execute_action(action()).await.unwrap();
    let token = executor.repo.claim.lock().unwrap().unwrap();
    // Another run's stop leaves this one running.
    executor.stops.request(generate_uuid_v7()).await.unwrap();
    executor.stops.request(token.as_uuid()).await.unwrap();
    drain(&executor).await;
    assert!(executor.runner.dropped.is_cancelled());
    assert_eq!(executor.runner.cancellations.lock().unwrap().len(), 1);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 1);
    let records = executor.repo.records.lock().unwrap();
    let [record] = records.as_slice() else {
        panic!("one record expected, got {records:?}");
    };
    assert!(!record.is_success);
    let result: ExecutionResult = serde_json::from_value(record.result.clone()).unwrap();
    assert!(result.stopped);
    assert_eq!(result.error.as_deref(), Some("Stopped"));
    // What ran before the stop stays on the record.
    assert_eq!(result.steps.len(), 1);
}

#[tokio::test]
async fn a_stopped_event_run_ends_for_good_and_says_it_was_stopped() {
    let executor = executor(Repo::default(), Runner::default());
    let run = event_run();
    let mut execution = Box::pin(executor.execute(&run, std::future::pending()));
    assert!(futures::poll!(&mut execution).is_pending());
    executor.stops.request(run.token.as_uuid()).await.unwrap();
    let result = execution.await;
    assert_eq!(result.outcome, EventRunOutcome::Interrupted);
    assert!(executor.runner.dropped.is_cancelled());
    let record = result.record.unwrap();
    let result: ExecutionResult = serde_json::from_value(record.result).unwrap();
    assert!(result.stopped);
}

#[tokio::test]
async fn a_failed_run_is_not_marked_stopped() {
    let executor = executor(
        Repo::default(),
        Runner {
            fail_run: true,
            ..Runner::default()
        },
    );
    executor.runner.finish.cancel();
    executor.execute_action(action()).await.unwrap();
    drain(&executor).await;
    let records = executor.repo.records.lock().unwrap();
    let result: ExecutionResult = serde_json::from_value(records[0].result.clone()).unwrap();
    assert!(!result.stopped);
    // An unstopped record leaves the field out, as older records do.
    assert!(records[0].result.get("stopped").is_none());
}

#[derive(Default)]
struct SponsorshipTestState {
    action: Option<ScheduledAction>,
    records: Vec<crate::sponsorship::SponsorshipRecord>,
    pause_calls: Vec<(Uuid, crate::sponsorship::SponsorshipPauseReason)>,
    next_version: i64,
    account_id: Option<Uuid>,
    membership_generation: i64,
    team_id: Option<Uuid>,
    payer_eligible: bool,
    spent_micro_usd: i64,
}

#[derive(Clone)]
struct InMemorySponsorshipRepo {
    state: Arc<Mutex<SponsorshipTestState>>,
}

impl InMemorySponsorshipRepo {
    fn active(action: ScheduledAction) -> Self {
        Self {
            state: Arc::new(Mutex::new(SponsorshipTestState {
                action: Some(action),
                next_version: 1,
                membership_generation: 1,
                payer_eligible: true,
                ..SponsorshipTestState::default()
            })),
        }
    }
}

impl crate::sponsorship::SponsorshipRepository for InMemorySponsorshipRepo {
    fn record_task<'a>(
        &'a self,
        action: &'a ScheduledAction,
        task: &'a serde_json::Value,
    ) -> futures::future::BoxFuture<'a, Result<bool>> {
        let mut state = self.state.lock().unwrap();
        let stored = state
            .action
            .as_mut()
            .filter(|stored| stored.configuration_revision == action.configuration_revision);
        let recorded = stored.map(|stored| stored.task = task.clone()).is_some();
        Box::pin(async move { Ok(recorded) })
    }

    fn resolve_payer_context<'a>(
        &'a self,
        owner: &'a RoxUserIdStr<'static>,
        _action_id: Option<Uuid>,
        _since: Option<chrono::DateTime<chrono::Utc>>,
    ) -> futures::future::BoxFuture<'a, Result<crate::sponsorship::PayerContext>> {
        let state = self.state.lock().unwrap().clone();
        let ctx = crate::sponsorship::PayerContext {
            payer_user_id: owner.clone(),
            payer_account_id: state.account_id,
            membership_generation: state.membership_generation,
            team_id: state.team_id,
            payer_eligible: state.payer_eligible,
            spent_micro_usd: state.spent_micro_usd,
            held_micro_usd: 0,
        };
        Box::pin(async move { Ok(ctx) })
    }

    fn load_latest_for_action(
        &self,
        action_id: Uuid,
    ) -> futures::future::BoxFuture<
        '_,
        Result<(
            Option<ScheduledAction>,
            Option<crate::sponsorship::SponsorshipRecord>,
        )>,
    > {
        let state = self.state.lock().unwrap();
        let action = state.action.clone().filter(|a| a.id == Some(action_id));
        let latest = state
            .records
            .iter()
            .rev()
            .find(|r| r.action_id == action_id)
            .cloned();
        Box::pin(async move { Ok((action, latest)) })
    }

    fn insert_confirmed_consent(
        &self,
        consent: crate::sponsorship::NewSponsorshipConsent,
    ) -> futures::future::BoxFuture<'_, Result<crate::sponsorship::SponsorshipRecord>> {
        let mut state = self.state.lock().unwrap();
        let version = state.next_version;
        state.next_version += 1;
        for rec in state.records.iter_mut().filter(|r| {
            r.action_id == consent.action_id
                && matches!(
                    r.status,
                    crate::sponsorship::SponsorshipStatus::Confirmed
                        | crate::sponsorship::SponsorshipStatus::Paused
                )
        }) {
            rec.status = crate::sponsorship::SponsorshipStatus::Superseded;
        }
        let record = crate::sponsorship::SponsorshipRecord {
            action_id: consent.action_id,
            terms_version: version,
            configuration_revision: consent.configuration_revision,
            scope_digest: consent.scope_digest,
            terms_digest: consent.terms_digest,
            job_name: consent.job_name,
            actions_snapshot: consent.actions_snapshot,
            trigger_snapshot: consent.trigger_snapshot,
            payer_user_id: consent.payer_user_id,
            payer_account_id: consent.payer_account_id,
            membership_generation: consent.membership_generation,
            team_id: consent.team_id,
            term: consent.term,
            ceiling_micro_usd: consent.ceiling_micro_usd,
            status: crate::sponsorship::SponsorshipStatus::Confirmed,
            pause_reason: None,
            confirmed_at: Utc::now(),
            revoked_at: None,
        };
        state.records.push(record.clone());
        Box::pin(async move { Ok(record) })
    }

    fn pause_paid_runs(
        &self,
        action_id: Uuid,
        judged_terms: Option<i64>,
        reason: crate::sponsorship::SponsorshipPauseReason,
    ) -> futures::future::BoxFuture<'_, Result<()>> {
        let mut state = self.state.lock().unwrap();
        state.pause_calls.push((action_id, reason));
        let latest_terms = state
            .records
            .iter()
            .filter(|r| r.action_id == action_id)
            .map(|r| r.terms_version)
            .max();
        if latest_terms != judged_terms {
            return Box::pin(async { Ok(()) });
        }
        if let Some(action) = state.action.as_mut().filter(|a| a.id == Some(action_id)) {
            action.enabled = false;
        }
        if let Some(rec) = state.records.iter_mut().rev().find(|r| {
            r.action_id == action_id
                && matches!(
                    r.status,
                    crate::sponsorship::SponsorshipStatus::Confirmed
                        | crate::sponsorship::SponsorshipStatus::Paused
                )
        }) {
            rec.status = crate::sponsorship::SponsorshipStatus::Paused;
            rec.pause_reason = Some(reason);
        }
        Box::pin(async { Ok(()) })
    }

    fn revoke_consent<'a>(
        &'a self,
        action_id: Uuid,
        _revoked_by: &'a RoxUserIdStr<'static>,
    ) -> futures::future::BoxFuture<'a, Result<Option<crate::sponsorship::SponsorshipRecord>>> {
        let mut state = self.state.lock().unwrap();
        if let Some(action) = state.action.as_mut().filter(|a| a.id == Some(action_id)) {
            action.enabled = false;
        }
        let updated = state
            .records
            .iter_mut()
            .rev()
            .find(|r| {
                r.action_id == action_id
                    && r.status != crate::sponsorship::SponsorshipStatus::Superseded
            })
            .map(|rec| {
                rec.status = crate::sponsorship::SponsorshipStatus::Revoked;
                rec.pause_reason = Some(crate::sponsorship::SponsorshipPauseReason::ConsentRevoked);
                rec.revoked_at = Some(Utc::now());
                rec.clone()
            });
        Box::pin(async move { Ok(updated) })
    }
}

impl Clone for SponsorshipTestState {
    fn clone(&self) -> Self {
        Self {
            action: self.action.clone(),
            records: self.records.clone(),
            pause_calls: self.pause_calls.clone(),
            next_version: self.next_version,
            account_id: self.account_id,
            membership_generation: self.membership_generation,
            team_id: self.team_id,
            payer_eligible: self.payer_eligible,
            spent_micro_usd: self.spent_micro_usd,
        }
    }
}

struct PrepareHookRunner {
    preparations: AtomicUsize,
    calls: AtomicUsize,
    on_prepare: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl PrepareHookRunner {
    fn with_hook(hook: impl FnOnce() + Send + 'static) -> Self {
        Self {
            preparations: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            on_prepare: Mutex::new(Some(Box::new(hook))),
        }
    }
}

impl ScheduledAgentRunner for PrepareHookRunner {
    async fn prepare(&self, _: &ScheduledAction, handle: &mut ExecutionHandle) -> Result<()> {
        self.preparations.fetch_add(1, Ordering::SeqCst);
        handle.resource = Some(ExecutionResource {
            resource_type: ExecutionResourceType::Chat,
            id: "run-chat".into(),
        });
        if let Some(hook) = self.on_prepare.lock().unwrap().take() {
            hook();
        }
        Ok(())
    }

    async fn run_rest(&self, _: &ScheduledAction, _: &mut ExecutionHandle) -> Result<()> {
        Ok(())
    }

    async fn cancel(&self, _: &ScheduledAction, _: &ExecutionHandle) -> Result<()> {
        Ok(())
    }

    async fn run(
        &self,
        _: &ScheduledAction,
        _: &mut ExecutionHandle,
        _: RoutineRun<'_>,
    ) -> Result<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn modifying_paid_action_after_queueing_without_changing_job_id_denies_send_even_with_active_membership()
 {
    let queued = action();
    let job_id = queued.id.unwrap();
    let repo = Arc::new(InMemorySponsorshipRepo::active(queued.clone()));
    let gate = Arc::new(crate::sponsorship::RepositorySponsorshipGate::new(
        Arc::clone(&repo),
    ));
    gate.confirm_current_test_helper(&queued).await;

    let repo_hook = Arc::clone(&repo);
    let runner = Arc::new(PrepareHookRunner::with_hook(move || {
        let mut state = repo_hook.state.lock().unwrap();
        assert!(state.payer_eligible);
        let live = state.action.as_mut().unwrap();
        // Same job_id, active membership unchanged, paid task modified after queueing.
        assert_eq!(live.id, Some(job_id));
        live.task =
            json!({"model": "test", "prompt": "system", "user_prompt": "mutated-in-flight"});
    }));

    let exec_repo = Arc::new(Repo::default());
    let executor = InProcessExecutor::new(
        Arc::clone(&exec_repo),
        Arc::clone(&runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_sponsorship(gate.clone());

    // Queue start & preparation succeed before the in-flight modification happens.
    let progress = executor.execute_action(queued.clone()).await.unwrap();
    assert_eq!(progress.action_id, job_id);
    executor.tracker.close();
    tokio::time::timeout(Duration::from_secs(1), executor.tracker.wait())
        .await
        .unwrap();

    // Paid send MUST NOT execute under the old consent even with active membership.
    assert_eq!(runner.preparations.load(Ordering::SeqCst), 1);
    assert_eq!(runner.calls.load(Ordering::SeqCst), 0);

    let records = exec_repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert!(!records[0].is_success);
    assert_eq!(
        records[0].result["error"],
        crate::sponsorship::SponsorshipPauseReason::ScopeChanged.message()
    );

    use crate::sponsorship::ScheduledSponsorshipGate;
    let view = gate.view_sponsorship(&queued).await.unwrap();
    assert_eq!(
        view.pause_reason,
        Some(crate::sponsorship::SponsorshipPauseReason::ScopeChanged)
    );
    assert_eq!(view.status, crate::sponsorship::SponsorshipStatus::Paused);
}

#[tokio::test]
async fn an_sdk_release_after_queueing_keeps_consent_and_sends() {
    let mut queued = action();
    queued.task["sdk"] = json!("0.3.0+ctx.a");
    let repo = Arc::new(InMemorySponsorshipRepo::active(queued.clone()));
    let gate = Arc::new(crate::sponsorship::RepositorySponsorshipGate::new(
        Arc::clone(&repo),
    ));
    gate.confirm_current_test_helper(&queued).await;

    let repo_hook = Arc::clone(&repo);
    let runner = Arc::new(PrepareHookRunner::with_hook(move || {
        let mut state = repo_hook.state.lock().unwrap();
        // The code checked unchanged against a new SDK: only the recorded
        // version moves, as the upgrade bookkeeping writes it.
        state.action.as_mut().unwrap().task["sdk"] = json!("0.4.0+ctx.b");
    }));

    let exec_repo = Arc::new(Repo::default());
    let executor = InProcessExecutor::new(
        Arc::clone(&exec_repo),
        Arc::clone(&runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_sponsorship(gate.clone());

    executor.execute_action(queued.clone()).await.unwrap();
    executor.tracker.close();
    tokio::time::timeout(Duration::from_secs(1), executor.tracker.wait())
        .await
        .unwrap();

    assert_eq!(runner.calls.load(Ordering::SeqCst), 1);
    use crate::sponsorship::ScheduledSponsorshipGate;
    let view = gate.view_sponsorship(&queued).await.unwrap();
    assert_eq!(
        view.status,
        crate::sponsorship::SponsorshipStatus::Confirmed
    );
}

#[tokio::test]
async fn revoking_consent_after_queueing_blocks_paid_send_and_exposes_pause_reason() {
    let queued = action();
    let job_id = queued.id.unwrap();
    let repo = Arc::new(InMemorySponsorshipRepo::active(queued.clone()));
    let gate = Arc::new(crate::sponsorship::RepositorySponsorshipGate::new(
        Arc::clone(&repo),
    ));
    gate.confirm_current_test_helper(&queued).await;

    let repo_hook = Arc::clone(&repo);
    let runner = Arc::new(PrepareHookRunner::with_hook(move || {
        use crate::sponsorship::SponsorshipRepository;
        let owner = RoxUserIdStr::parse_from_str(USER).unwrap();
        let mut state = repo_hook.state.lock().unwrap();
        if let Some(rec) = state
            .records
            .iter_mut()
            .rev()
            .find(|r| r.action_id == job_id)
        {
            rec.status = crate::sponsorship::SponsorshipStatus::Revoked;
            rec.pause_reason = Some(crate::sponsorship::SponsorshipPauseReason::ConsentRevoked);
            rec.revoked_at = Some(Utc::now());
        }
        let _ = (
            &owner,
            &<InMemorySponsorshipRepo as SponsorshipRepository>::revoke_consent,
        );
    }));

    let exec_repo = Arc::new(Repo::default());
    let executor = InProcessExecutor::new(
        Arc::clone(&exec_repo),
        Arc::clone(&runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_sponsorship(gate.clone());

    executor.execute_action(queued.clone()).await.unwrap();
    executor.tracker.close();
    tokio::time::timeout(Duration::from_secs(1), executor.tracker.wait())
        .await
        .unwrap();

    assert_eq!(runner.calls.load(Ordering::SeqCst), 0);
    let records = exec_repo.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert!(!records[0].is_success);
    assert_eq!(
        records[0].result["error"],
        crate::sponsorship::SponsorshipPauseReason::ConsentRevoked.message()
    );

    use crate::sponsorship::ScheduledSponsorshipGate;
    let view = gate.view_sponsorship(&queued).await.unwrap();
    assert_eq!(view.status, crate::sponsorship::SponsorshipStatus::Revoked);
    assert_eq!(
        view.pause_reason,
        Some(crate::sponsorship::SponsorshipPauseReason::ConsentRevoked)
    );

    // Event runs also see revocation before send and fail without calling runner.
    let mut ev = event_run();
    repo.state.lock().unwrap().action = Some(ev.action.clone());
    gate.confirm_current_test_helper(&ev.action).await;
    gate.revoke_sponsorship(
        &ev.action,
        ev.action.owner_user().unwrap(),
        crate::sponsorship::RevokeSponsorshipRequest::default(),
    )
    .await
    .unwrap();
    ev.run.pending.action_id = ev.action.id.unwrap();
    let ev_result = executor.execute(&ev, std::future::pending()).await;
    assert_eq!(ev_result.outcome, EventRunOutcome::Failed);
    assert_eq!(runner.calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn legacy_unconfirmed_expired_and_membership_changed_schedules_pause_paid_runs() {
    let legacy = action();
    let repo = Arc::new(InMemorySponsorshipRepo::active(legacy.clone()));
    let gate = Arc::new(crate::sponsorship::RepositorySponsorshipGate::new(
        Arc::clone(&repo),
    ));
    let runner = Arc::new(PrepareHookRunner::with_hook(|| {}));
    let exec_repo = Arc::new(Repo::default());
    let executor = InProcessExecutor::new(
        Arc::clone(&exec_repo),
        Arc::clone(&runner),
        Arc::new(Live::default()),
        TaskTracker::new(),
        CancellationToken::new(),
    )
    .with_sponsorship(gate.clone());

    let err = executor.execute_action(legacy.clone()).await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<crate::sponsorship::SponsorshipDenied>()
            .map(|d| d.reason),
        Some(crate::sponsorship::SponsorshipPauseReason::MissingConsent)
    );
    assert_eq!(runner.calls.load(Ordering::SeqCst), 0);

    // Confirm and then bump membership_generation -> queue start pauses with MembershipChanged.
    gate.confirm_current_test_helper(&legacy).await;
    repo.state.lock().unwrap().membership_generation = 2;
    let err = executor.execute_action(legacy.clone()).await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<crate::sponsorship::SponsorshipDenied>()
            .map(|d| d.reason),
        Some(crate::sponsorship::SponsorshipPauseReason::MembershipChanged)
    );
    use crate::sponsorship::ScheduledSponsorshipGate;
    let view = gate.view_sponsorship(&legacy).await.unwrap();
    assert_eq!(
        view.pause_reason,
        Some(crate::sponsorship::SponsorshipPauseReason::MembershipChanged)
    );
    assert_eq!(runner.calls.load(Ordering::SeqCst), 0);
}

impl crate::sponsorship::RepositorySponsorshipGate<InMemorySponsorshipRepo> {
    async fn confirm_current_test_helper(&self, action: &ScheduledAction) {
        use crate::sponsorship::ScheduledSponsorshipGate;
        self.confirm_sponsorship(
            action,
            action.owner_user().unwrap(),
            crate::sponsorship::ConfirmSponsorshipRequest {
                ceiling_micro_usd: 5_000_000,
                ends_at: None,
                scope_digest: None,
            },
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn a_bots_run_starts_only_with_its_share_of_the_daily_limit() {
    use crate::block_reasons::RoutinePriority;
    use crate::bot_limits::BotLimitGate;
    use crate::bot_limits::fakes::{DOLLAR, World, action_of};

    let world = Arc::new(World::default());
    world.sizes.lock().unwrap().user = Some(5 * DOLLAR);
    let bot = world.bot();
    let first = world.routine("Digest", bot, RoutinePriority::Important);
    let second = world.routine("Standup", bot, RoutinePriority::Important);
    let gate = Arc::new(BotLimitGate::new(
        Arc::new(DisabledSponsorshipGate),
        world.keeper(),
    ));
    let bots_executor = || {
        executor(Repo::default(), Runner::default())
            .with_run_log(world.clone())
            .with_sponsorship(gate.clone())
    };

    let running = bots_executor();
    running
        .execute_action(action_of(&world, first))
        .await
        .unwrap();

    // The run in progress may still spend all of it: this one is put off with
    // its firing, or its event, still due.
    let refusing = bots_executor();
    let due = action_of(&world, second);
    let refused = refusing.execute_action(due.clone()).await;
    assert!(refused.unwrap_err().is::<BotLimitReached>());
    drain(&refusing).await;
    assert_eq!(world.postponed.lock().unwrap().len(), 1);
    assert_eq!(refusing.repo.rescheduled.load(Ordering::SeqCst), 0);
    assert!(refusing.repo.records.lock().unwrap().is_empty());
    let of_event = event_run();
    let of_event = ClaimedEventRun {
        action: due.clone(),
        run: AuthorizedEventRun {
            pending: PendingEventRun {
                action_id: second,
                ..of_event.run.pending
            },
            ..of_event.run
        },
        ..of_event
    };
    let result = bots_executor()
        .execute(&of_event, std::future::pending())
        .await;
    assert_eq!(result.unfinished, Some(Unfinished::Postponed));
    assert_eq!(
        world.postponed.lock().unwrap().last(),
        Some(&of_event.token.as_uuid())
    );
    assert!(world.ended.lock().unwrap().is_empty());

    // Started by hand it takes no firing, so there is nothing to keep.
    let by_hand = bots_executor();
    let later = Some(Utc::now() + chrono::Duration::hours(1));
    let refused = by_hand
        .execute_action(ScheduledAction {
            next_run_at: later,
            ..due
        })
        .await;
    assert!(refused.unwrap_err().is::<BotLimitReached>());
    drain(&by_hand).await;
    assert_eq!(*world.ended.lock().unwrap(), [RunStatus::LimitReached]);
    assert_eq!(by_hand.runner.preparations.load(Ordering::SeqCst), 0);
    assert_eq!(by_hand.repo.releases.load(Ordering::SeqCst), 1);

    // Spent for good: the firing isn't even claimed.
    world.spend(bot, 5 * DOLLAR);
    let stopped = bots_executor();
    let refused = stopped.execute_action(action_of(&world, second)).await;
    assert!(refused.unwrap_err().is::<BotLimitReached>());
    assert_eq!(stopped.repo.claims.load(Ordering::SeqCst), 0);

    running.cancellation.cancel();
    drain(&running).await;
}

#[test]
fn a_run_stopped_at_its_cap_ends_as_a_limit_not_a_failure() {
    let action = action();
    for error in [
        anyhow::Error::from(RunHalted::SpendCapReached),
        BotLimitReached::DailyLimit.into(),
    ] {
        let result = Err(error);
        let handle = ExecutionHandle::default();
        let finished = finished_run(
            &action,
            &handle,
            None,
            RunTrigger::Scheduled,
            Utc::now(),
            &result,
        )
        .unwrap();
        assert_eq!(finished.end, RunEnd::AiLimitReached);
        assert_eq!(RunStatus::of(&result), RunStatus::LimitReached);
    }
}

/// The first step of a run of routine `id`.
fn step_of(id: Uuid) -> agent_attribution::context::RoutineRun {
    agent_attribution::context::RoutineRun {
        routine_id: id,
        run_id: Uuid::from_u128(1),
        root_id: id,
        step: Some(0),
    }
}

#[tokio::test]
async fn routine_code_is_admitted_only_under_a_live_consent() {
    use crate::sponsorship::{RepositorySponsorshipGate, SponsoredRoutines, SponsorshipRepository};
    use ai_billing_core::admission::RoutineConsents;

    let paid = action();
    let id = paid.id.unwrap();
    let repo = Arc::new(InMemorySponsorshipRepo::active(paid.clone()));
    let gate = Arc::new(RepositorySponsorshipGate::new(Arc::clone(&repo)));
    let routines = SponsoredRoutines::new(gate.clone());
    let refused = Err(AiAdmissionError::RoutineConsent);
    assert_eq!(routines.check(step_of(id)).await, refused);

    gate.confirm_current_test_helper(&paid).await;
    assert_eq!(routines.check(step_of(id)).await, Ok(()));

    let owner = RoxUserIdStr::parse_from_str(USER).unwrap();
    repo.revoke_consent(id, &owner).await.unwrap();
    assert_eq!(routines.check(step_of(id)).await, refused);
}

#[tokio::test]
async fn an_owner_is_asked_to_consent_to_a_paid_call_the_check_missed() {
    use crate::sponsorship::{
        RepositorySponsorshipGate, ScheduledSponsorshipGate, SponsoredRoutines,
        SponsorshipPauseReason, SponsorshipStatus,
    };
    use ai_billing_core::admission::RoutineConsents;

    let mut judged_free = action();
    judged_free.task = json!({ "steps": [{
        "type": "code",
        "title": "Decide",
        "source": "await (macro as any).ai.decide({})",
    }] });
    let id = judged_free.id.unwrap();
    let repo = Arc::new(InMemorySponsorshipRepo::active(judged_free.clone()));
    let gate = Arc::new(RepositorySponsorshipGate::new(Arc::clone(&repo)));
    let routines = SponsoredRoutines::new(gate.clone());
    assert_eq!(
        routines.check(step_of(id)).await,
        Err(AiAdmissionError::RoutineConsent)
    );
    // The step is known to be paid now, so the page asks for a consent.
    let found_paid = {
        let state = repo.state.lock().unwrap();
        assert_eq!(
            state.pause_calls,
            [(id, SponsorshipPauseReason::MissingConsent)]
        );
        state.action.clone().unwrap()
    };
    assert_eq!(found_paid.task["paid_code"], json!([{ "index": 0 }]));
    let view = gate.view_sponsorship(&found_paid).await.unwrap();
    assert_eq!(view.status, SponsorshipStatus::Unconfirmed);

    gate.confirm_current_test_helper(&found_paid).await;
    assert_eq!(routines.check(step_of(id)).await, Ok(()));
}

#[tokio::test]
async fn a_preview_retry_returns_its_id_without_preparing_or_releasing_another_workers_run() {
    let executor = executor(Repo::default(), Runner::default());
    let action = action();
    let request = TrialRequest {
        expected_revision: action.configuration_revision,
        idempotency_key: generate_uuid_v7(),
    };
    let trial = NewDryRun {
        by_person: false,
        event: None,
    };
    let receipt = executor
        .execute_trial(action, trial, request)
        .await
        .unwrap();
    assert_eq!(receipt.run_id, Some(request.idempotency_key));
    drain(&executor).await;
    assert_eq!(executor.runner.preparations.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.claims.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.releases.load(Ordering::SeqCst), 0);
    assert_eq!(executor.repo.rescheduled.load(Ordering::SeqCst), 0);
    assert!(executor.repo.records.lock().unwrap().is_empty());
}
