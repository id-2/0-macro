use super::*;
use crate::block_reasons::{
    BlockReason, BlockScope, BotRoutineRepo, OwnerDecision, PersonalBots, RoutinePreferences,
    RoutinePriority,
};
use crate::ports::RequestSessions;
use crate::sponsorship::RepositorySponsorshipGate;
use bot_id::BotId;

const CORRELATION: Uuid = Uuid::from_u128(31);
const SESSION: Uuid = Uuid::from_u128(32);

pub(super) type Service = ScheduledActionServiceImpl<
    FakeRepo,
    FakeExecutor,
    FakeGrants,
    TargetValidation<Sessions>,
    NoGithubLinks,
    crate::code_check::test::Checker,
    NoCodeUpgrades,
    Rollout,
>;

/// The agent `agent_task` runs is the owner's personal bot, and `SESSION` is
/// one of its conversations.
struct Bots(Arc<FakeRepo>);

pub(super) fn bot() -> BotId {
    BotId::new_from_uuid(serde_json::from_value(agent_task()["agent"]["bot_id"].clone()).unwrap())
}

#[async_trait::async_trait]
impl PersonalBots for Bots {
    async fn is_personal(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<bool> {
        Ok(owner.as_ref() == USER && bot_id == bot())
    }

    async fn of_session(&self, session: Uuid) -> Result<Option<BotId>> {
        Ok((session == SESSION).then(bot))
    }
}

#[async_trait::async_trait]
impl BotRoutineRepo for Bots {
    async fn add_reason(&self, _: &BlockScope, _: BlockReason) -> Result<Vec<Uuid>> {
        unimplemented!()
    }

    async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        let BlockScope::Routine(id) = scope else {
            unimplemented!()
        };
        let mut actions = self.0.actions.lock().unwrap();
        for bot in actions
            .iter_mut()
            .filter(|action| action.id == Some(*id))
            .filter_map(|action| action.bot.as_mut())
        {
            bot.block_reasons.retain(|kept| *kept != reason);
        }
        Ok(vec![*id])
    }

    async fn set_preferences(&self, id: Uuid, preferences: RoutinePreferences) -> Result<bool> {
        let mut actions = self.0.actions.lock().unwrap();
        let Some(bot) = actions
            .iter_mut()
            .find(|action| action.id == Some(id))
            .and_then(|action| action.bot.as_mut())
        else {
            return Ok(false);
        };
        bot.priority = preferences.priority.unwrap_or(bot.priority);
        bot.quiet = preferences.quiet.unwrap_or(bot.quiet);
        Ok(true)
    }

    async fn routines_of_bot(&self, _: &RoxUserIdStr<'static>, _: BotId) -> Result<Vec<Uuid>> {
        unimplemented!()
    }
}

struct OneSession;

#[async_trait::async_trait]
impl RequestSessions for OneSession {
    async fn session_of(&self, correlation: Uuid) -> Result<Option<Uuid>> {
        Ok((correlation == CORRELATION).then_some(SESSION))
    }
}

/// A scheduler that enforces payment consent, as the deployed one does.
pub(super) fn setup() -> Service {
    setup_with_sponsorship().0
}

fn setup_with_sponsorship() -> (Service, Arc<TestSponsorshipRepo>) {
    let repo = Arc::new(FakeRepo::default());
    let sponsorship = Arc::new(TestSponsorshipRepo {
        repo: Arc::clone(&repo),
        state: Mutex::new(TestSponsorshipState {
            next_version: 1,
            payer_eligible: true,
            ..TestSponsorshipState::default()
        }),
    });
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    tokio::spawn(async move { while rx.recv().await.is_some() {} });
    let service = ScheduledActionServiceImpl::new(
        Arc::clone(&repo),
        Arc::new(FakeExecutor::default()),
        tx,
        grants(&repo),
    )
    .with_event_routines(Rollout(Some(true)))
    .with_target_validation(TargetValidation::new(Arc::new(Sessions::default())))
    .with_code(
        Arc::new(crate::code_check::test::Checker::default()),
        Arc::new(NoCodeUpgrades),
    )
    .with_sponsorship(Arc::new(RepositorySponsorshipGate::new(Arc::clone(
        &sponsorship,
    ))))
    .with_run_sessions(Arc::new(OneSession))
    .with_personal_bots(
        Arc::new(Bots(Arc::clone(&repo))),
        Arc::new(Bots(Arc::clone(&repo))),
    );
    (service, sponsorship)
}

/// The bot's own program, through the SDK: its credential names its session.
pub(super) fn bot_program() -> RunCaller {
    RunCaller {
        correlation: Some(CORRELATION),
        ..Requester::Program.into()
    }
}

/// The bot's routine tool, which an internal service calls for it.
fn bot_tool() -> RunCaller {
    RunCaller {
        agent: Some(bot()),
        ..Requester::Program.into()
    }
}

pub(super) fn bots_routine() -> ActionConfiguration {
    ActionConfiguration {
        task: agent_task(),
        ..configuration(false)
    }
}

fn code_routine() -> ActionConfiguration {
    program_configuration(
        json!({ "type": "cron", "schedule": "0 0 9 * * *", "timezone": "UTC" }),
        json!([{ "type": "code", "title": "File it", "source": "export async function main() {}" }]),
    )
}

pub(super) async fn create(
    service: &Service,
    input: ActionConfiguration,
    caller: impl Into<RunCaller>,
) -> Result<ScheduledAction> {
    service
        .create_action_from(&user_principal(), input, caller.into(), None)
        .await
        .map(SavedAction::into_action)
}

pub(super) fn block(service: &Service, id: Uuid, reasons: &[BlockReason]) {
    let mut actions = service.repo.actions.lock().unwrap();
    let action = actions
        .iter_mut()
        .find(|action| action.id == Some(id))
        .unwrap();
    action.bot.as_mut().unwrap().block_reasons = reasons.to_vec();
}

/// A routine its owner tried out and switched on.
async fn switched_on(service: &Service) -> Uuid {
    let created = create(service, bots_routine(), Requester::Person)
        .await
        .unwrap();
    let id = created.id.unwrap();
    block(service, id, &[]);
    service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn a_program_prepares_a_bots_routine_and_only_its_owner_switches_it_on() {
    for program in [bot_program(), bot_tool(), Requester::Program.into()] {
        let service = setup();
        let created = create(&service, bots_routine(), program).await.unwrap();
        let id = created.id.unwrap();
        assert!(!created.enabled);
        let binding = created.bot.unwrap();
        assert_eq!(binding.bot_id, bot());
        assert_eq!(binding.block_reasons, [BlockReason::AwaitingDryRun]);

        assert_policy(
            service.set_enabled(edit_receipt(id), true, program).await,
            ActionPolicyError::NeedsOwner(OwnerDecision::EnableRoutine),
        );
        assert_policy(
            service
                .update_action(edit_receipt(id), update(bots_routine()), program)
                .await,
            ActionPolicyError::NeedsOwner(OwnerDecision::EnableRoutine),
        );

        // Its owner has to see what it does first.
        assert_policy(
            service
                .set_enabled(edit_receipt(id), true, Requester::Person)
                .await,
            ActionPolicyError::NotTriedOut,
        );
        block(&service, id, &[]);
        let on = service
            .set_enabled(edit_receipt(id), true, Requester::Person)
            .await
            .unwrap();
        assert!(on.enabled);
        let off = service
            .set_enabled(edit_receipt(id), false, program)
            .await
            .unwrap();
        assert!(!off.enabled);
    }
}

#[tokio::test]
async fn a_personal_bot_creates_and_switches_on_no_routine_but_its_own() {
    let service = setup();
    for program in [bot_program(), bot_tool()] {
        for enabled in [true, false] {
            let input = ActionConfiguration {
                enabled,
                ..code_routine()
            };
            assert_policy(
                create(&service, input, program).await,
                ActionPolicyError::NeedsOwner(OwnerDecision::CreateRoutine),
            );
        }
    }
    assert!(service.repo.actions.lock().unwrap().is_empty());

    // Any other agent's program is served as before.
    let unbound = create(&service, code_routine(), Requester::Program)
        .await
        .unwrap();
    let id = unbound.id.unwrap();
    assert!(unbound.enabled && unbound.bot.is_none());
    let off = service
        .set_enabled(edit_receipt(id), false, bot_program())
        .await
        .unwrap();
    assert!(!off.enabled);
    assert_policy(
        service
            .set_enabled(edit_receipt(id), true, bot_program())
            .await,
        ActionPolicyError::NeedsOwner(OwnerDecision::EnableRoutine),
    );
    let mut recoded = code_routine();
    recoded.enabled = false;
    recoded.task["steps"][0]["source"] = json!("export async function main() { /* other */ }");
    assert_policy(
        service
            .update_action(edit_receipt(id), update(recoded), bot_program())
            .await,
        ActionPolicyError::NeedsOwner(OwnerDecision::ChangeRoutine),
    );
    let on = service
        .set_enabled(edit_receipt(id), true, Requester::Program)
        .await
        .unwrap();
    assert!(on.enabled);
}

#[tokio::test]
async fn changing_what_a_bots_routine_does_sends_it_back_to_be_tried_out() {
    for caller in [bot_program(), Requester::Person.into()] {
        let service = setup();
        let id = switched_on(&service).await;
        let mut renamed = bots_routine();
        renamed.name = "Renamed".into();
        let updated = service
            .update_action(edit_receipt(id), update(renamed.clone()), caller)
            .await
            .unwrap();
        assert!(updated.enabled);
        assert!(updated.bot.unwrap().block_reasons.is_empty());

        let mut retasked = renamed;
        retasked.task["user_prompt"] = json!("something else");
        let updated = service
            .update_action(edit_receipt(id), update(retasked), caller)
            .await
            .unwrap();
        assert!(!updated.enabled);
        assert_eq!(
            updated.bot.unwrap().block_reasons,
            [BlockReason::AwaitingDryRun]
        );
    }
}

#[tokio::test]
async fn a_bots_routine_is_switched_on_without_agreeing_to_pay() {
    let (service, sponsorship) = setup_with_sponsorship();
    let created = create(&service, bots_routine(), Requester::Person)
        .await
        .unwrap();
    let id = created.id.unwrap();
    assert!(!created.enabled, "nobody has tried it out");
    assert_eq!(
        created.bot.unwrap().block_reasons,
        [BlockReason::AwaitingDryRun]
    );

    block(&service, id, &[]);
    let on = service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();
    assert!(on.enabled);
    let stored = service.repo.get_action(&id).await.unwrap().unwrap();
    assert!(stored.enabled);
    assert!(sponsorship.state.lock().unwrap().records.is_empty());

    // Any other paid routine still waits for its owner's consent.
    let mut unbound = bots_routine();
    unbound.task["agent"]["bot_id"] = json!(bot_id::ROX_NEW_BOT_ID);
    let created = create(&service, unbound, Requester::Person).await.unwrap();
    assert!(created.bot.is_none() && !created.enabled);
}

#[tokio::test]
async fn only_the_owner_resumes_after_failures_and_other_reasons_stay() {
    let service = setup();
    let id = switched_on(&service).await;
    block(
        &service,
        id,
        &[BlockReason::Failures, BlockReason::BotPaused],
    );

    assert_policy(
        service
            .set_enabled(edit_receipt(id), true, bot_program())
            .await,
        ActionPolicyError::NeedsOwner(OwnerDecision::ResumeRoutine),
    );
    let resumed = service
        .set_enabled(edit_receipt(id), true, Requester::Person)
        .await
        .unwrap();
    assert_eq!(resumed.bot.unwrap().block_reasons, [BlockReason::BotPaused]);

    // Still blocked, so it doesn't run by hand either.
    assert_policy(
        service.execute_action_now(owner_receipt(id)).await,
        ActionPolicyError::Blocked(vec![BlockReason::BotPaused]),
    );
    block(&service, id, &[]);
    service.execute_action_now(owner_receipt(id)).await.unwrap();
}

#[tokio::test]
async fn only_the_owner_changes_a_bots_routines_priority() {
    let service = setup();
    let important = RoutinePreferences {
        priority: Some(RoutinePriority::Important),
        quiet: None,
    };
    let id = create(&service, bots_routine(), Requester::Person)
        .await
        .unwrap()
        .id
        .unwrap();

    for program in [bot_program(), Requester::Program.into()] {
        assert_policy(
            service
                .set_preferences(owner_receipt(id), important, program)
                .await,
            ActionPolicyError::NeedsOwner(OwnerDecision::ChangePreferences),
        );
    }
    let changed = service
        .set_preferences(owner_receipt(id), important, Requester::Person)
        .await
        .unwrap();
    assert_eq!(changed.bot.unwrap().priority, RoutinePriority::Important);

    let unbound = create(&service, code_routine(), Requester::Person)
        .await
        .unwrap();
    assert_policy(
        service
            .set_preferences(
                owner_receipt(unbound.id.unwrap()),
                important,
                Requester::Person,
            )
            .await,
        ActionPolicyError::NotBotRoutine,
    );
}

#[tokio::test]
async fn a_bots_routine_does_nothing_but_ask_that_bot() {
    let service = setup();
    let mixed = json!([
        { "type": "code", "title": "File it", "source": "export async function main() {}" },
        { "type": "agent", "agent": agent_task()["agent"], "instructions": "Summarize" },
    ]);
    let daily = json!({ "type": "cron", "schedule": "0 0 9 * * *", "timezone": "UTC" });
    assert_policy(
        create(
            &service,
            program_configuration(daily.clone(), mixed.clone()),
            Requester::Person,
        )
        .await,
        ActionPolicyError::BotRoutineOnlyAsksBot,
    );

    let id = create(&service, bots_routine(), Requester::Person)
        .await
        .unwrap()
        .id
        .unwrap();
    let other = json!([{
        "type": "agent",
        "agent": { "bot_id": bot_id::ROX_NEW_BOT_ID },
        "instructions": "Summarize",
    }]);
    for (steps, refusal) in [
        (mixed, ActionPolicyError::BotRoutineOnlyAsksBot),
        (other, ActionPolicyError::BelongsToOtherBot),
    ] {
        let input = program_configuration(daily.clone(), steps);
        assert_policy(
            service
                .update_action(edit_receipt(id), update(input), Requester::Person)
                .await,
            refusal,
        );
    }
}
