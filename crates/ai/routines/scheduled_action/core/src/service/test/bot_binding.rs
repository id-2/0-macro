use super::*;
use crate::block_reasons::{
    BlockReason, BlockScope, BotRoutineRepo, OwnerDecision, PersonalBots, RoutinePreferences,
    RoutinePriority,
};
use crate::ports::RequestSessions;
use crate::sponsorship::RepositorySponsorshipGate;
use crate::target_validation::test::OTHER_BOT;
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
        let theirs = [bot(), BotId::new_from_uuid(OTHER_BOT)];
        Ok(owner.as_ref() == USER && theirs.contains(&bot_id))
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

pub(super) fn code_routine() -> ActionConfiguration {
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
        service
            .execute_action_now(owner_receipt(id), Requester::Person)
            .await,
        ActionPolicyError::Blocked(vec![BlockReason::BotPaused]),
    );
    block(&service, id, &[]);
    service
        .execute_action_now(owner_receipt(id), Requester::Person)
        .await
        .unwrap();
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

/// `routine` has a run in progress, whose agent works in `SESSION`.
pub(super) fn start_run(service: &Service, routine: &ScheduledAction) {
    service.repo.running.lock().unwrap().push(RunningRun {
        routine_id: routine.id.unwrap(),
        parent_id: routine.parent_id(),
        owner: routine.owner.clone(),
        run_id: SESSION,
    });
}

/// `routine`'s code step.
pub(super) fn code_of(routine: &ScheduledAction) -> RunCaller {
    RunCaller {
        routine: routine.id,
        ..Requester::Program.into()
    }
}

pub(super) async fn make(
    service: &Service,
    prompt: &str,
    caller: RunCaller,
    key: &str,
) -> Result<ScheduledAction> {
    let mut input = bots_routine();
    input.task["user_prompt"] = json!(prompt);
    let key = Some(SubRoutineKey::new(key).unwrap());
    service
        .create_action_from(&user_principal(), input, caller, key)
        .await
        .map(SavedAction::into_action)
}

fn reasons(action: &ScheduledAction) -> &[BlockReason] {
    &action.bot.as_ref().unwrap().block_reasons
}

/// Its owner switched the parent on, code and all. Each run gives its bot the
/// day's work anew, which must not wait for them every time.
#[tokio::test]
async fn what_a_routines_code_makes_for_a_bot_runs_with_its_parents_consent() {
    let service = setup();
    let parent = create(&service, code_routine(), Requester::Person)
        .await
        .unwrap();
    start_run(&service, &parent);

    let child = make(&service, "monday", code_of(&parent), "daily")
        .await
        .unwrap();
    assert!(child.enabled);
    assert_eq!(child.bot.as_ref().unwrap().bot_id, bot());
    assert!(reasons(&child).is_empty());
    let again = make(&service, "tuesday", code_of(&parent), "daily")
        .await
        .unwrap();
    assert_eq!(again.id, child.id);
    assert!(again.enabled && reasons(&again).is_empty());

    // Its owner's own choice still stands.
    let id = child.id.unwrap();
    service
        .set_enabled(edit_receipt(id), false, Requester::Person)
        .await
        .unwrap();
    let kept = make(&service, "wednesday", code_of(&parent), "daily")
        .await
        .unwrap();
    assert!(!kept.enabled);

    // Changed outside a run it is a routine like any other.
    let mut changed = bots_routine();
    changed.task["user_prompt"] = json!("something else");
    let changed = service
        .update_action(edit_receipt(id), update(changed), Requester::Person)
        .await
        .unwrap();
    assert_eq!(reasons(&changed), [BlockReason::AwaitingDryRun]);
}

#[tokio::test]
async fn a_bots_run_makes_sub_routines_only_for_itself() {
    let service = setup();
    let id = switched_on(&service).await;
    let parent = service.repo.get_action(&id).await.unwrap().unwrap();
    start_run(&service, &parent);

    let child = make(&service, "follow up", bot_program(), "a")
        .await
        .unwrap();
    assert!(child.enabled && reasons(&child).is_empty());

    // Another bot may be allowed what this one isn't, and code asks nobody.
    let mut of_other = bots_routine();
    of_other.task["agent"]["bot_id"] = json!(OTHER_BOT);
    let of_other = create(&service, of_other, bot_program()).await.unwrap();
    assert!(!of_other.enabled);
    assert_eq!(reasons(&of_other), [BlockReason::AwaitingDryRun]);
    assert_policy(
        create(&service, code_routine(), bot_program()).await,
        ActionPolicyError::NeedsOwner(OwnerDecision::CreateRoutine),
    );

    // Nor does a routine nobody has tried out pass anything on.
    block(&service, id, &[BlockReason::AwaitingDryRun]);
    let untried = make(&service, "later", bot_program(), "b").await.unwrap();
    assert!(!untried.enabled);
    assert_eq!(reasons(&untried), [BlockReason::AwaitingDryRun]);
}

/// A definition its owner saved before bots' routines were kept apart.
#[tokio::test]
async fn a_definition_that_mixes_code_with_a_bot_still_spawns() {
    let service = setup();
    let parent = create(&service, code_routine(), Requester::Person)
        .await
        .unwrap();
    service.repo.actions.lock().unwrap()[0].task["sub_routines"] = json!([{
        "id": "follow_up",
        "name": "Follow up",
        "trigger": { "type": "once", "after_minutes": 60 },
        "steps": [
            { "type": "code", "title": "File it", "source": "export async function main() {}" },
            { "type": "agent", "agent": agent_task()["agent"], "instructions": "Summarize" },
        ],
    }]);
    start_run(&service, &parent);

    for (caller, key) in [(code_of(&parent), "a"), (bot_program(), "b")] {
        let request =
            serde_json::from_value(json!({ "subRoutine": "follow_up", "key": key })).unwrap();
        let spawned = service
            .spawn_sub_routine(&user_principal(), request, caller)
            .await
            .unwrap()
            .into_action();
        assert_eq!(spawned.parent_id(), parent.id);
        assert!(spawned.bot.is_none());
    }
}

/// An ordinary routine whose code writes as its owner.
fn writes_as_me() -> ActionConfiguration {
    let mut input = code_routine();
    input.task["dangerously_operate_as_user"] = json!(true);
    input
}

#[tokio::test]
async fn an_api_key_manages_ordinary_routines_as_their_owner() {
    let key = Requester::Credential;
    let service = setup();
    let made = create(&service, writes_as_me(), key).await.unwrap();
    let id = made.id.unwrap();
    assert!(made.enabled && made.bot.is_none());

    for enabled in [false, true] {
        let set = service
            .set_enabled(edit_receipt(id), enabled, key)
            .await
            .unwrap();
        assert_eq!(set.enabled, enabled);
    }
    let mut recoded = writes_as_me();
    recoded.task["steps"][0]["source"] = json!("export async function main() { /* other */ }");
    let changed = service
        .update_action(edit_receipt(id), update(recoded), key)
        .await
        .unwrap();
    assert!(changed.enabled);
    service
        .execute_action_now(owner_receipt(id), key)
        .await
        .unwrap();

    // An agent's program still can't do the same.
    assert_policy(
        create(&service, writes_as_me(), Requester::Program).await,
        ActionPolicyError::OwnerIdentityNeedsPerson,
    );
}

#[tokio::test]
async fn an_api_key_is_a_program_to_a_bots_routine() {
    let key = Requester::Credential;
    let service = setup();
    let prepared = create(&service, bots_routine(), key).await.unwrap();
    assert!(!prepared.enabled);
    assert_eq!(reasons(&prepared), [BlockReason::AwaitingDryRun]);

    let id = switched_on(&service).await;
    assert_policy(
        service.execute_action_now(owner_receipt(id), key).await,
        ActionPolicyError::NeedsOwner(OwnerDecision::RunRoutine),
    );
    let quiet = RoutinePreferences {
        priority: None,
        quiet: Some(true),
    };
    assert_policy(
        service.set_preferences(owner_receipt(id), quiet, key).await,
        ActionPolicyError::NeedsOwner(OwnerDecision::ChangePreferences),
    );
    assert_policy(
        service.view_sponsorship(owner_receipt(id), key).await,
        ActionPolicyError::SponsorshipSessionRequired,
    );
    service
        .set_enabled(edit_receipt(id), false, key)
        .await
        .unwrap();
    assert_policy(
        service.set_enabled(edit_receipt(id), true, key).await,
        ActionPolicyError::NeedsOwner(OwnerDecision::EnableRoutine),
    );
}

#[tokio::test]
async fn an_api_key_turns_no_ordinary_routine_into_a_bots_that_runs() {
    let service = setup();
    let ordinary = create(&service, code_routine(), Requester::Credential)
        .await
        .unwrap();
    assert!(ordinary.enabled);

    let daily = json!({ "type": "cron", "schedule": "0 0 9 * * *", "timezone": "UTC" });
    let asks_bot = json!([
        { "type": "agent", "agent": agent_task()["agent"], "instructions": "Read my mail" },
    ]);
    let bound = service
        .update_action(
            edit_receipt(ordinary.id.unwrap()),
            update(program_configuration(daily, asks_bot)),
            Requester::Credential,
        )
        .await
        .unwrap();
    assert!(!bound.enabled);
    assert_eq!(bound.bot.as_ref().unwrap().bot_id, bot());
    assert_eq!(reasons(&bound), [BlockReason::AwaitingDryRun]);
}

/// A routine from before bots' routines were kept apart belongs to no bot, but
/// one of its steps asks one.
#[tokio::test]
async fn only_the_owner_changes_an_unbound_routine_that_asks_a_bot() {
    for caller in [Requester::Credential, Requester::Program] {
        let service = setup();
        let made = create(&service, code_routine(), Requester::Person)
            .await
            .unwrap();
        let id = made.id.unwrap();
        let mixed = json!([
            { "type": "code", "title": "File it", "source": "export async function main() {}" },
            { "type": "agent", "agent": agent_task()["agent"], "instructions": "Summarize" },
        ]);
        service.repo.actions.lock().unwrap()[0].task["steps"] = mixed.clone();
        let daily = json!({ "type": "cron", "schedule": "0 0 9 * * *", "timezone": "UTC" });
        let mut retold = mixed;
        retold[1]["instructions"] = json!("Send it to everybody");
        let retold = program_configuration(daily, retold);

        assert_policy(
            service
                .update_action(edit_receipt(id), update(retold.clone()), caller)
                .await,
            ActionPolicyError::NeedsOwner(OwnerDecision::ChangeRoutine),
        );
        assert_policy(
            service.view_sponsorship(owner_receipt(id), caller).await,
            ActionPolicyError::SponsorshipSessionRequired,
        );
        let off = service
            .set_enabled(edit_receipt(id), false, caller)
            .await
            .unwrap();
        assert!(!off.enabled);
        let consent = crate::sponsorship::ConfirmSponsorshipRequest {
            ceiling_micro_usd: 2_500_000,
            ends_at: None,
            scope_digest: None,
        };
        service
            .confirm_sponsorship(owner_receipt(id), Requester::Person, consent)
            .await
            .unwrap();
        assert_policy(
            service.set_enabled(edit_receipt(id), true, caller).await,
            ActionPolicyError::NeedsOwner(OwnerDecision::EnableRoutine),
        );
        service
            .update_action(edit_receipt(id), update(retold), Requester::Person)
            .await
            .unwrap();
    }
}

/// A program would believe it chose the model; the run would ignore it.
#[tokio::test]
async fn a_program_names_no_model_for_a_personal_bot() {
    let service = setup();
    let on_model = || {
        let mut input = bots_routine();
        input.task["model"] = json!("anthropic/claude-sonnet-5-5");
        input
    };
    let id = switched_on(&service).await;
    for caller in [bot_program(), bot_tool(), Requester::Program.into()] {
        assert_policy(
            create(&service, on_model(), caller).await,
            ActionPolicyError::BotModelIsRoxs,
        );
        assert_policy(
            service
                .update_action(edit_receipt(id), update(on_model()), caller)
                .await,
            ActionPolicyError::BotModelIsRoxs,
        );
    }

    // One saved with a model before still takes every other change, and what
    // its owner saves in the app is theirs.
    let old = create(&service, on_model(), Requester::Person)
        .await
        .unwrap();
    let mut renamed = on_model();
    renamed.name = "Renamed".to_owned();
    renamed.enabled = false;
    service
        .update_action(
            edit_receipt(old.id.unwrap()),
            update(renamed),
            Requester::Program,
        )
        .await
        .unwrap();

    // Nor may the code of a routine its owner saved stop working.
    let parent = create(&service, code_routine(), Requester::Person)
        .await
        .unwrap();
    start_run(&service, &parent);
    for (caller, refused) in [(code_of(&parent), false), (bot_program(), true)] {
        let made = service
            .create_action_from(&user_principal(), on_model(), caller, None)
            .await;
        assert_eq!(made.is_err(), refused);
    }
}
