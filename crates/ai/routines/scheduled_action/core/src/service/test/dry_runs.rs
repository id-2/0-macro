use super::bot_binding::{
    Service, block, bot, bot_program, bots_routine, code_of, code_routine, create, make, setup,
    start_run,
};
use super::*;
use crate::block_reasons::BlockReason;
use crate::bot_limits::fakes::{DOLLAR, World};
use crate::dry_run::{
    DefinitionDigest, DraftedAction, DryRunEvents, DryRunRecords, DryRuns, RoutinePermissions,
    StoredDryRun,
};
use crate::event_runs::AuthorizedEventRun;
use crate::run_lifecycle::RunStatus;
use bot_id::BotId;

const RUN: Uuid = Uuid::from_u128(77);

/// Trials on record and what routines are allowed.
#[derive(Default)]
struct Trials {
    /// What the owner tried out to the end.
    tried: Mutex<Option<DefinitionDigest>>,
    /// Each change of what routines may do: the trial it follows, or `None`
    /// when it was ended.
    allowed: Mutex<Vec<(Uuid, Option<Option<Uuid>>)>>,
    end_fails: Mutex<bool>,
    /// Whether an event is found.
    event: bool,
}

#[async_trait::async_trait]
impl DryRunRecords for Trials {
    async fn latest(&self, _: Uuid) -> Result<Option<StoredDryRun>> {
        Ok(self.tried.lock().unwrap().map(|definition| StoredDryRun {
            run_id: RUN,
            status: RunStatus::Completed,
            by_person: true,
            definition: definition.to_string(),
            started_at: Utc::now(),
            finished_at: Some(Utc::now()),
        }))
    }

    async fn tried_out(&self, _: Uuid, definition: DefinitionDigest) -> Result<Option<Uuid>> {
        let tried = *self.tried.lock().unwrap();
        Ok((tried == Some(definition)).then_some(RUN))
    }
}

#[async_trait::async_trait]
impl RoutinePermissions for Trials {
    async fn drafts(&self, run: Uuid) -> Result<Vec<DraftedAction>> {
        assert_eq!(run, RUN);
        Ok(vec![DraftedAction {
            action_type: Some("send_email".into()),
            summary: "Send email to ada@example.com".into(),
            details: Default::default(),
            recipients: vec!["ada@example.com".into()],
            content: None,
        }])
    }

    async fn allow(
        &self,
        owner: &RoxUserIdStr<'static>,
        of: BotId,
        routine: Uuid,
        run: Option<Uuid>,
    ) -> Result<()> {
        assert_eq!((owner, of), (&user(), bot()));
        self.allowed.lock().unwrap().push((routine, Some(run)));
        Ok(())
    }

    async fn allow_also(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: Uuid,
        _: Uuid,
    ) -> Result<()> {
        unimplemented!("only the executor does")
    }

    async fn end(&self, _: &RoxUserIdStr<'static>, _: BotId, routine: Uuid) -> Result<()> {
        anyhow::ensure!(!*self.end_fails.lock().unwrap(), "storage unavailable");
        self.allowed.lock().unwrap().push((routine, None));
        Ok(())
    }
}

#[async_trait::async_trait]
impl DryRunEvents for Trials {
    async fn last_matching(&self, routine: &ScheduledAction) -> Result<Option<AuthorizedEventRun>> {
        Ok(self
            .event
            .then(|| crate::program_runner::test::email_run(routine)))
    }
}

fn trying(trials: &Arc<Trials>) -> Service {
    setup().with_dry_runs(DryRuns {
        records: trials.clone(),
        permissions: trials.clone(),
        events: trials.clone(),
    })
}

async fn created(service: &Service, input: ActionConfiguration) -> Uuid {
    create(service, input, Requester::Person)
        .await
        .unwrap()
        .id
        .unwrap()
}

/// What the store does when the owner's trial of `id` completes.
async fn tried_out(service: &Service, trials: &Trials, id: Uuid) {
    let stored = service.repo.get_action(&id).await.unwrap().unwrap();
    *trials.tried.lock().unwrap() =
        Some(DefinitionDigest::of(&stored.task, &stored.trigger).unwrap());
    block(service, id, &[]);
}

#[tokio::test]
async fn a_routine_waiting_to_be_tried_out_runs_only_as_a_trial() {
    let service = trying(&Arc::default());
    let id = created(&service, bots_routine()).await;

    assert_policy(
        service
            .execute_action_now(owner_receipt(id), Requester::Person)
            .await,
        ActionPolicyError::Blocked(vec![BlockReason::AwaitingDryRun]),
    );
    for (caller, by_person) in [(Requester::Person.into(), true), (bot_program(), false)] {
        service
            .execute_dry_run(owner_receipt(id), caller)
            .await
            .unwrap();
        let trial = service.executor.trials.lock().unwrap().pop();
        assert_eq!(trial, Some((by_person, None)));
    }

    // What else stops it stops a trial too.
    block(
        &service,
        id,
        &[BlockReason::AwaitingDryRun, BlockReason::DailyLimit],
    );
    assert_policy(
        service
            .execute_dry_run(owner_receipt(id), Requester::Person)
            .await,
        ActionPolicyError::Blocked(vec![BlockReason::DailyLimit]),
    );
    assert!(service.executor.trials.lock().unwrap().is_empty());
    assert!(service.executor.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_routine_that_waits_for_events_is_tried_on_the_last_one() {
    for found in [true, false] {
        let service = trying(&Arc::new(Trials {
            event: found,
            ..Trials::default()
        }));
        let input = ActionConfiguration {
            trigger: configuration(true).trigger,
            ..bots_routine()
        };
        let id = created(&service, input).await;
        service
            .execute_dry_run(owner_receipt(id), Requester::Person)
            .await
            .unwrap();
        let (_, event) = service.executor.trials.lock().unwrap().pop().unwrap();
        assert_eq!(event.is_some(), found);
    }
}

#[tokio::test]
async fn only_a_personal_bots_routine_has_trials() {
    let service = trying(&Arc::default());
    let id = created(&service, configuration(false)).await;
    assert_policy(
        service
            .execute_dry_run(owner_receipt(id), Requester::Person)
            .await,
        ActionPolicyError::NotBotRoutine,
    );
}

#[tokio::test]
async fn switching_a_routine_on_allows_what_its_trial_drafted_until_it_changes() {
    let trials = Arc::new(Trials::default());
    let service = trying(&trials);
    let id = created(&service, bots_routine()).await;
    tried_out(&service, &trials, id).await;
    let shown = service
        .latest_dry_run(view_receipt(id))
        .await
        .unwrap()
        .unwrap();
    assert!(shown.current);
    assert_eq!(shown.drafts[0].recipients, ["ada@example.com"]);

    let on = service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();
    assert!(on.enabled);
    assert_eq!(
        *trials.allowed.lock().unwrap(),
        [(id, Some(Some(RUN)))],
        "the trial's drafts are what it may do"
    );

    let mut changed = bots_routine();
    changed.task["user_prompt"] = json!("something else");
    let off = service
        .update_action(edit_receipt(id), update(changed), Requester::Person)
        .await
        .unwrap();
    assert!(!off.enabled);
    assert_eq!(trials.allowed.lock().unwrap().last(), Some(&(id, None)));
    let shown = service
        .latest_dry_run(view_receipt(id))
        .await
        .unwrap()
        .unwrap();
    assert!(!shown.current, "it tried out something else");
}

/// A routine from before trials runs on as it is, and its owner switching it
/// off and on again allows it nothing.
#[tokio::test]
async fn an_older_routine_needs_no_trial_and_is_allowed_nothing() {
    let trials = Arc::new(Trials::default());
    let service = trying(&trials);
    let id = created(&service, bots_routine()).await;
    block(&service, id, &[]);
    service.repo.actions.lock().unwrap()[0].enabled = true;

    let mut renamed = bots_routine();
    renamed.name = "Renamed".into();
    let kept = service
        .update_action(edit_receipt(id), update(renamed), Requester::Person)
        .await
        .unwrap();
    assert!(kept.enabled);
    assert!(trials.allowed.lock().unwrap().is_empty());

    for enabled in [false, true] {
        service
            .set_enabled(edit_receipt(id), enabled, Requester::Person)
            .await
            .unwrap();
    }
    assert_eq!(*trials.allowed.lock().unwrap(), [(id, Some(None))]);
}

/// Its parent's code changes a sub-routine and switches it back on without
/// anybody: its owner's own trial of it allows nothing new by that.
#[tokio::test]
async fn a_program_gives_its_sub_routine_no_permissions() {
    let trials = Arc::new(Trials::default());
    let service = trying(&trials);
    let parent = create(&service, code_routine(), Requester::Person)
        .await
        .unwrap();
    start_run(&service, &parent);
    let child = make(&service, "monday", code_of(&parent), "daily")
        .await
        .unwrap();
    let id = child.id.unwrap();
    tried_out(&service, &trials, id).await;

    // Off with its parent, it is switched back on by the parent's next run.
    {
        let mut actions = service.repo.actions.lock().unwrap();
        let stored = actions
            .iter_mut()
            .find(|action| action.id == Some(id))
            .unwrap();
        stored.enabled = false;
        stored.sub_routine.as_mut().unwrap().paused_by_parent = true;
    }
    let on = make(&service, "monday", code_of(&parent), "daily")
        .await
        .unwrap();
    assert!(on.enabled);
    assert!(trials.allowed.lock().unwrap().is_empty());

    // It works on with other words only once the old ones' permissions ended.
    *trials.end_fails.lock().unwrap() = true;
    let failed = make(&service, "tuesday", code_of(&parent), "daily").await;
    assert!(failed.is_err());
    let stored = service.repo.get_action(&id).await.unwrap().unwrap();
    assert_eq!(stored.task["user_prompt"], "monday");
    *trials.end_fails.lock().unwrap() = false;
    let changed = make(&service, "tuesday", code_of(&parent), "daily")
        .await
        .unwrap();
    assert!(changed.enabled);
    assert_eq!(*trials.allowed.lock().unwrap(), [(id, None)]);
}

/// The limit's own reviews look at routines now and then; one saved once it is
/// spent has to be stopped at once.
#[tokio::test]
async fn saving_a_bots_routine_reviews_its_owners_limit() {
    let world = Arc::new(World::default());
    let own = world.bot();
    let held = world.routine("Held", own, Default::default());
    world.spend(own, 60 * DOLLAR);
    let service = setup().with_bot_limits(world.keeper());

    created(&service, bots_routine()).await;

    assert_eq!(world.reasons(held), [BlockReason::DailyLimit]);
}

#[tokio::test]
async fn a_versioned_preview_checks_the_saved_target_before_starting_a_run() {
    use crate::dry_run::TrialRequest;

    let trials = Arc::new(Trials::default());
    let service = trying(&trials);
    let id = created(&service, bots_routine()).await;
    let action = service.repo.get_action(&id).await.unwrap().unwrap();
    let request = TrialRequest {
        expected_revision: action.configuration_revision,
        idempotency_key: RUN,
    };
    assert_policy(
        service
            .start_trial(
                owner_receipt(id),
                TrialRequest {
                    expected_revision: request.expected_revision.next().unwrap(),
                    ..request
                },
            )
            .await,
        ActionPolicyError::UpdateConflict,
    );
    block(&service, id, &[BlockReason::DailyLimit]);
    assert_policy(
        service.start_trial(owner_receipt(id), request).await,
        ActionPolicyError::Blocked(vec![BlockReason::DailyLimit]),
    );
    block(&service, id, &[]);
    service.repo.actions.lock().unwrap()[0].task = code_routine().task;
    assert_policy(
        service.start_trial(owner_receipt(id), request).await,
        ActionPolicyError::BotRoutineOnlyAsksBot,
    );
    assert!(service.executor.trials.lock().unwrap().is_empty());
    assert!(service.executor.calls.lock().unwrap().is_empty());
    assert!(trials.allowed.lock().unwrap().is_empty());
}

#[test]
fn a_preview_receives_no_instructions_or_execution_mode_from_the_editor() {
    use crate::dry_run::TrialRequest;
    use serde_json::json;

    let mut input = json!({ "expectedRevision": 1, "idempotencyKey": RUN });
    assert!(serde_json::from_value::<TrialRequest>(input.clone()).is_ok());
    input["mode"] = json!("live");
    assert!(serde_json::from_value::<TrialRequest>(input).is_err());
    for invalid in [
        json!({ "expectedRevision": 0, "idempotencyKey": RUN }),
        json!({ "expectedRevision": 1 }),
        json!({ "expectedRevision": 1, "idempotencyKey": RUN, "task": {} }),
    ] {
        assert!(serde_json::from_value::<TrialRequest>(invalid).is_err());
    }
}

#[test]
fn an_addressed_preview_exposes_only_the_action_kind() {
    let draft = DraftedAction {
        action_type: Some("send_email".into()),
        summary: "Send email to ada@example.com".into(),
        recipients: vec!["ada@example.com".into()],
        details: Default::default(),
        content: Some(serde_json::json!({"body": "private"})),
    };
    let view = crate::dry_run::TrialDraft::from(draft);
    assert_eq!(
        serde_json::to_value(view).unwrap(),
        serde_json::json!({"summary": "send_email"})
    );
}

#[tokio::test]
async fn a_lost_receipt_can_be_recovered_after_the_daily_limit_is_spent() {
    let trials = Arc::new(Trials::default());
    let service = trying(&trials);
    let id = created(&service, bots_routine()).await;
    let action = service.repo.get_action(&id).await.unwrap().unwrap();
    let request = crate::dry_run::TrialRequest {
        expected_revision: action.configuration_revision,
        idempotency_key: Uuid::from_u128(300),
    };
    *service.repo.trial_receipt.lock().unwrap() = Some((id, request, RUN));
    block(&service, id, &[BlockReason::DailyLimit]);
    let receipt = service
        .start_trial(owner_receipt(id), request)
        .await
        .unwrap();
    assert_eq!(receipt.run_id, RUN);
    let fresh = crate::dry_run::TrialRequest {
        idempotency_key: Uuid::from_u128(301),
        ..request
    };
    assert_policy(
        service.start_trial(owner_receipt(id), fresh).await,
        ActionPolicyError::Blocked(vec![BlockReason::DailyLimit]),
    );
    assert!(service.executor.trials.lock().unwrap().is_empty());
    assert!(trials.allowed.lock().unwrap().is_empty());
}

#[test]
fn a_stale_trial_is_an_unknown_outcome_and_never_an_expired_approval() {
    use crate::dry_run::{TrialMode, TrialReceipt, TrialView};
    use crate::models::MAX_ACTION_TIME;

    let now = Utc::now();
    let mut view = TrialView {
        receipt: TrialReceipt {
            run_id: RUN,
            revision: 1,
            mode: TrialMode::DryRun,
        },
        status: RunStatus::Running,
        started_at: now,
        finished_at: None,
        claim_expired: false,
        drafts: Vec::new(),
    };
    view.check_claim(None, now);
    assert!(!view.claim_expired);
    view.started_at = now - MAX_ACTION_TIME - chrono::Duration::seconds(1);
    view.check_claim(Some(now), now);
    assert!(!view.claim_expired);
    view.check_claim(Some(view.started_at + MAX_ACTION_TIME), now);
    assert!(view.claim_expired);
    assert_eq!(view.status, RunStatus::Running);
    assert!(view.finished_at.is_none());
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(json["claimExpired"], true);
    view.check_claim(None, now);
    assert!(view.claim_expired);
    view.status = RunStatus::WaitingForOwner;
    view.check_claim(None, now);
    assert!(!view.claim_expired);
    view.status = RunStatus::Completed;
    view.finished_at = Some(now);
    view.check_claim(None, now);
    assert!(!view.claim_expired);
}
