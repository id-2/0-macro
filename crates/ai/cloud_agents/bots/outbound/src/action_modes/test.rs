use std::{
    pin::Pin,
    sync::{Arc, Mutex},
};

use agent_correlation_core::program_actions::{ProgramActions, ProgramRequest, ProgramVerdict};
use ai_toolset::action_policy::{Action, ActionMode, ActionType, RunMode};
use ai_usage_core::{BotSession, BotSessions, RoutineUsage};
use async_trait::async_trait;
use bot_id::BotId;
use bots_core::{
    action_modes::{
        ActionModes, ActionModesError, HeldAnswer, Origin, Review,
        models::{ActionModeSetting, ActionOutcome, ActionRequest, AutomationAction, Caller},
        ports::{AutomationRuns, BotRun, HeldCalls, Skills},
    },
    lifecycle::BotPauses,
    ports::BotError,
};
use rootcause::Report;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::{
    dry_run::RoutinePermissions as _,
    run_lifecycle::NoRunLog,
    waiting_runs::{OwnerAnswer, OwnerAnswers as _},
};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{BotProgramActions, PgActionModes, RoutineActionModes, RoutineRuns};

mod other_agents;

const OWNER: &str = "macro|owner@example.com";
const OTHER: &str = "macro|other@example.com";
const FRIEND: &str = "friend@example.com";
const STRANGER: &str = "stranger@example.com";

/// The run in progress, whether the bot is paused, and what was recorded.
#[derive(Default)]
struct World {
    run: Mutex<BotRun>,
    paused: Mutex<bool>,
    recorded: Mutex<Vec<(Uuid, String, String)>>,
    log_fails: Mutex<bool>,
}

#[async_trait]
impl AutomationRuns for World {
    async fn run_of(&self, _: Uuid) -> Result<BotRun, Report> {
        Ok(*self.run.lock().unwrap())
    }

    async fn record_external_action(
        &self,
        run: Uuid,
        kind: &str,
        summary: &str,
    ) -> Result<(), Report> {
        if *self.log_fails.lock().unwrap() {
            return Err(rootcause::report!("the run ended").into_dynamic());
        }
        self.recorded
            .lock()
            .unwrap()
            .push((run, kind.to_owned(), summary.to_owned()));
        Ok(())
    }

    async fn set_waiting(&self, _: Uuid, _: bool) -> Result<(), Report> {
        Ok(())
    }
}

#[async_trait]
impl BotPauses for World {
    async fn is_paused(&self, _: BotId) -> Result<bool, BotError> {
        Ok(*self.paused.lock().unwrap())
    }
}

/// A skill that is on.
const ANOTHER_SKILL: Uuid = Uuid::from_u128(0x5e);

/// The one skill the owner turned off.
struct OneSkillOff(Uuid);

#[async_trait]
impl Skills for OneSkillOff {
    async fn turned_off(&self, _: BotId) -> Result<std::collections::HashSet<Uuid>, Report> {
        Ok([self.0].into())
    }

    async fn any_skill(&self, ids: &[Uuid]) -> Result<bool, Report> {
        Ok(ids.contains(&ANOTHER_SKILL))
    }
}

struct Rig {
    pool: PgPool,
    world: Arc<World>,
    modes: Arc<ActionModes<PgActionModes>>,
    bot: BotId,
    session: Uuid,
}

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from_email(id.trim_start_matches("macro|")).unwrap()
}

fn person() -> Caller {
    Caller {
        user: user(OWNER),
        is_program: false,
    }
}

fn program() -> Caller {
    Caller {
        is_program: true,
        ..person()
    }
}

async fn insert_agent(pool: &PgPool, harness: &str) -> BotId {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Mail', $2, true, $3)",
        id,
        format!("bot-{}", id.simple()),
        OWNER,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', $2, 'claude-opus-4-5', 'all', false)",
        id,
        harness,
    )
    .execute(pool)
    .await
    .unwrap();
    BotId::new_from_uuid(id)
}

/// A session of `bot` whose turn no person started.
async fn insert_session(pool: &PgPool, bot: BotId) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, status, turn_action_id, turn_prompter_kind) VALUES ($1, $2, $3, 'test', 'in-memory', '/workspace', 'disconnected', $1, 'system')",
        id,
        OWNER,
        bot.as_uuid(),
    )
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn rig(pool: PgPool) -> Rig {
    for id in [OWNER, OTHER] {
        let account = Uuid::now_v7();
        let email = id.trim_start_matches("macro|");
        sqlx::query!(
            "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)",
            account,
            email,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#,
            id,
            email,
            account,
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    let bot = insert_agent(&pool, "in-memory").await;
    let session = insert_session(&pool, bot).await;
    let world = Arc::new(World::default());
    Rig {
        modes: Arc::new(ActionModes::new(
            PgActionModes::new(pool.clone()),
            world.clone(),
            world.clone(),
        )),
        world,
        pool,
        bot,
        session,
    }
}

fn email_to(address: &str) -> Action {
    Action::request(
        "POST",
        "/email/messages",
        None,
        &json!({"message": {"subject": "Report", "to": [{"email": address}]}}),
    )
}

impl Rig {
    async fn set(&self, action_type: ActionType, mode: ActionMode) {
        self.modes
            .set_mode(&person(), self.bot, ActionModeSetting { action_type, mode })
            .await
            .unwrap();
    }

    async fn review(&self, action: &Action) -> Review {
        self.modes
            .review(self.session, action, Origin::Tool)
            .await
            .unwrap()
    }

    async fn asked(&self, action: &Action) -> ActionRequest {
        match self.review(action).await {
            Review::Ask(request) => *request,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    async fn stopped(&self, action: &Action) -> &'static str {
        match self.review(action).await {
            Review::Stop(stop) => stop.code,
            other => panic!("expected a stop, got {other:?}"),
        }
    }

    async fn runs(&self, action: &Action) -> bool {
        matches!(self.review(action).await, Review::Run(_))
    }

    /// Move every request `hours` into the past.
    async fn age(&self, hours: i32) {
        sqlx::query!(
            "UPDATE bot_action_requests SET created_at = created_at - make_interval(hours => $1), expires_at = expires_at - make_interval(hours => $1)",
            hours,
        )
        .execute(&self.pool)
        .await
        .unwrap();
    }

    fn in_automation(&self, automation: Uuid) {
        *self.world.run.lock().unwrap() = BotRun {
            automation: Some(automation),
            mode: RunMode::Execute,
            ..BotRun::default()
        };
    }

    async fn automation(&self) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO scheduled_action (id, owner, name, kind, task, schedule, timezone, enabled) VALUES ($1, $2, 'Report', 'agent', '{}', '0 9 * * *', 'UTC', false)",
            id,
            OWNER,
        )
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }
}

/// A team's or an outside runtime's agent has no modes: nothing is asked,
/// stored or changed for it.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn any_other_agent_is_left_as_it_was(pool: PgPool) {
    let rig = rig(pool).await;
    let external = insert_agent(&rig.pool, "cursor").await;
    let session = insert_session(&rig.pool, external).await;
    for action in [
        email_to(STRANGER),
        Action::request("POST", "/auth/user/stripe/plan", None, &json!({})),
        Action::tool("ShinyNewTool", &json!({})),
    ] {
        let review = rig
            .modes
            .review(session, &action, Origin::Tool)
            .await
            .unwrap();
        assert_eq!(review, Review::NotPersonal);
    }
    assert!(matches!(
        rig.modes.modes(&person(), external).await,
        Err(ActionModesError::NotFound)
    ));
    let asked = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM bot_action_requests"#)
        .fetch_one(&rig.pool)
        .await
        .unwrap();
    assert_eq!(asked, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_new_bot_reads_and_edits_alone_and_asks_for_the_rest(pool: PgPool) {
    let rig = rig(pool).await;
    for setting in rig.modes.modes(&person(), rig.bot).await.unwrap() {
        let expected = match setting.action_type {
            ActionType::Read | ActionType::EditWorkspace => ActionMode::DoIt,
            _ => ActionMode::AskFirst,
        };
        assert_eq!(setting.mode, expected, "{}", setting.action_type);
    }
    assert!(rig.runs(&Action::tool("ReadThread", &json!({}))).await);
    let document = Action::request("POST", "/documents", None, &json!({"name": "Plan"}));
    assert!(rig.runs(&document).await);
    let request = rig.asked(&email_to(FRIEND)).await;
    assert_eq!(request.recipients, [FRIEND]);
    assert_eq!(request.summary, "Send email to friend@example.com: Report");
}

/// An approval lets exactly that content happen, once.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approval_is_good_for_one_action_of_the_same_content(pool: PgPool) {
    let rig = rig(pool).await;
    let request = rig.asked(&email_to(FRIEND)).await;
    // Asking again while it waits is the same question.
    assert_eq!(rig.asked(&email_to(FRIEND)).await.id, request.id);
    rig.modes
        .answer_request(&person(), rig.bot, request.id, true)
        .await
        .unwrap();

    assert_ne!(rig.asked(&email_to(STRANGER)).await.id, request.id);
    let Review::Run(permit) = rig.review(&email_to(FRIEND)).await else {
        panic!("the approved email goes out");
    };
    assert_eq!(permit.request(), Some(request.id));
    assert_ne!(rig.asked(&email_to(FRIEND)).await.id, request.id);
    assert!(matches!(
        rig.modes
            .answer_request(&person(), rig.bot, request.id, true)
            .await,
        Err(ActionModesError::AlreadyAnswered)
    ));
}

/// A day later the owner's "approve" does nothing, whether it comes through
/// the request or through a call that still waits; and an approval given in
/// time is not kept past it.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn nothing_happens_on_an_approval_after_its_day(pool: PgPool) {
    let rig = rig(pool).await;
    let request = rig.asked(&email_to(FRIEND)).await;
    rig.age(25).await;
    assert!(matches!(
        rig.modes
            .answer_request(&person(), rig.bot, request.id, true)
            .await,
        Err(ActionModesError::Expired)
    ));
    assert_ne!(rig.asked(&email_to(FRIEND)).await.id, request.id);

    let held = rig.asked(&email_to(STRANGER)).await;
    rig.age(25).await;
    let review = rig
        .modes
        .answered(
            rig.session,
            &email_to(STRANGER),
            &held,
            HeldAnswer::Approved,
        )
        .await
        .unwrap();
    assert!(matches!(review, Review::Stop(stop) if stop.code == "approval_expired"));

    let used_late = rig.asked(&email_to(FRIEND)).await;
    rig.modes
        .answer_request(&person(), rig.bot, used_late.id, true)
        .await
        .unwrap();
    rig.age(25).await;
    rig.asked(&email_to(FRIEND)).await;
}

/// A held call runs on its own approval, and only with the content it held.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_held_call_runs_only_as_it_was_approved(pool: PgPool) {
    let rig = rig(pool).await;
    let held = rig.asked(&email_to(FRIEND)).await;
    let changed = rig
        .modes
        .answered(
            rig.session,
            &email_to(STRANGER),
            &held,
            HeldAnswer::Approved,
        )
        .await
        .unwrap();
    assert!(matches!(changed, Review::Stop(stop) if stop.code == "approval_expired"));

    let review = rig
        .modes
        .answered(rig.session, &email_to(FRIEND), &held, HeldAnswer::Approved)
        .await
        .unwrap();
    assert!(matches!(review, Review::Run(permit) if permit.request() == Some(held.id)));

    let declined = rig.asked(&email_to(FRIEND)).await;
    let review = rig
        .modes
        .answered(
            rig.session,
            &email_to(FRIEND),
            &declined,
            HeldAnswer::Denied,
        )
        .await
        .unwrap();
    assert!(matches!(review, Review::Stop(stop) if stop.code == "owner_declined"));
}

/// A call that ended without the owner's yes leaves no approval behind, even
/// when the request was approved in the meantime: the next one asks.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_call_that_was_declined_ends_an_approval_of_its_request(pool: PgPool) {
    let rig = rig(pool).await;
    let action = email_to(FRIEND);
    for answer in [HeldAnswer::Denied, HeldAnswer::Withdrawn] {
        for by_program in [false, true] {
            let held = rig.asked(&action).await;
            rig.modes
                .answer_request(&person(), rig.bot, held.id, true)
                .await
                .unwrap();
            if by_program {
                rig.modes.resolve_request(&held, answer).await.unwrap();
            } else {
                let review = rig
                    .modes
                    .answered(rig.session, &action, &held, answer)
                    .await
                    .unwrap();
                assert!(matches!(review, Review::Stop(stop) if stop.code == "owner_declined"));
            }
            assert_ne!(rig.asked(&action).await.id, held.id);
        }
    }
}

/// What a call that is about to wait learns about its request.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_request_says_how_it_was_answered(pool: PgPool) {
    let rig = rig(pool).await;
    let action = email_to(FRIEND);
    for (approve, heard) in [(false, HeldAnswer::Denied), (true, HeldAnswer::Approved)] {
        let held = rig.asked(&action).await;
        assert_eq!(rig.modes.answer_to(&held).await.unwrap(), None);
        rig.modes
            .answer_request(&person(), rig.bot, held.id, approve)
            .await
            .unwrap();
        assert_eq!(rig.modes.answer_to(&held).await.unwrap(), Some(heard));
        if approve {
            // Used up by another call of the same content.
            assert!(rig.runs(&action).await);
            assert_eq!(
                rig.modes.answer_to(&held).await.unwrap(),
                Some(HeldAnswer::Withdrawn)
            );
        }
    }
}

/// The calls that waited, as they heard their answers; the first may fail.
#[derive(Default)]
struct Heard {
    fails: Mutex<bool>,
    answers: Mutex<Vec<(Uuid, bool)>>,
}

#[async_trait]
impl HeldCalls for Heard {
    async fn answer(
        &self,
        request: &ActionRequest,
        approved: bool,
        by: &RoxUserIdStr<'static>,
    ) -> Result<(), Report> {
        assert_eq!(*by, user(OWNER));
        if std::mem::take(&mut *self.fails.lock().unwrap()) {
            return Err(rootcause::report!("unreachable").into_dynamic());
        }
        self.answers.lock().unwrap().push((request.id, approved));
        Ok(())
    }
}

/// Whoever waits on a request hears its answer. One that could not be passed on
/// is passed on when the owner answers the same again; a different answer
/// changes nothing.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_answer_to_a_request_reaches_the_call_that_waits_on_it(pool: PgPool) {
    let rig = rig(pool).await;
    let heard = Arc::new(Heard::default());
    let modes = ActionModes::new(
        PgActionModes::new(rig.pool.clone()),
        rig.world.clone(),
        rig.world.clone(),
    )
    .with_held_calls(heard.clone());
    let answer = async |id, approve| modes.answer_request(&person(), rig.bot, id, approve).await;

    let first = rig.asked(&email_to(FRIEND)).await.id;
    answer(first, false).await.unwrap();
    assert_eq!(*heard.answers.lock().unwrap(), [(first, false)]);

    let second = rig.asked(&email_to(FRIEND)).await.id;
    *heard.fails.lock().unwrap() = true;
    assert!(matches!(
        answer(second, true).await,
        Err(ActionModesError::Internal(_))
    ));
    for approve in [false, true] {
        assert!(matches!(
            answer(second, approve).await,
            Err(ActionModesError::AlreadyAnswered)
        ));
    }
    assert_eq!(
        *heard.answers.lock().unwrap(),
        [(first, false), (second, true)]
    );
}

/// What the owner chose while a call waited wins over the approval.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_pause_during_the_wait_stops_the_approved_action(pool: PgPool) {
    let rig = rig(pool).await;
    let held = rig.asked(&email_to(FRIEND)).await;
    *rig.world.paused.lock().unwrap() = true;
    let review = rig
        .modes
        .answered(rig.session, &email_to(FRIEND), &held, HeldAnswer::Approved)
        .await
        .unwrap();
    assert!(matches!(review, Review::Stop(stop) if stop.code == "bot_paused"));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn choosing_do_it_grants_the_owners_addresses_until_it_is_taken_back(pool: PgPool) {
    let rig = rig(pool).await;
    sqlx::query!(
        "INSERT INTO email_links (id, rox_id, fusionauth_user_id, email_address, provider) VALUES ($1, $2, $2, 'Second@Example.com', 'GMAIL')",
        Uuid::now_v7(),
        OWNER,
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    rig.set(ActionType::SendEmail, ActionMode::DoIt).await;
    assert!(rig.runs(&email_to("owner@example.com")).await);
    assert!(rig.runs(&email_to("second@example.com")).await);
    rig.asked(&email_to(FRIEND)).await;

    // Taken back in the middle of a run: the next email asks.
    let grants = rig.modes.grants(&person(), rig.bot).await.unwrap();
    assert_eq!(grants.len(), 1);
    rig.modes
        .revoke_grant(&person(), rig.bot, grants[0].id)
        .await
        .unwrap();
    rig.asked(&email_to("owner@example.com")).await;

    // Another mode ends the grant too.
    rig.set(ActionType::SendEmail, ActionMode::DoIt).await;
    rig.set(ActionType::SendEmail, ActionMode::AskFirst).await;
    assert!(
        rig.modes
            .grants(&person(), rig.bot)
            .await
            .unwrap()
            .is_empty()
    );
}

/// Doing it "if I asked" needs the owner's own turn, not one that runs with
/// their name.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_the_owners_own_turn_counts_as_asking(pool: PgPool) {
    let rig = rig(pool).await;
    rig.set(ActionType::SendEmail, ActionMode::DoIfAsked).await;
    for (kind, prompter, runs) in [
        ("user", Some(OWNER), true),
        ("user", Some(OTHER), false),
        ("program", Some(OWNER), false),
        ("system", None, false),
    ] {
        sqlx::query!(
            "UPDATE agent_session SET turn_prompter_kind = $2, turn_prompter = $3 WHERE id = $1",
            rig.session,
            kind,
            prompter,
        )
        .execute(&rig.pool)
        .await
        .unwrap();
        assert_eq!(
            rig.runs(&email_to("owner@example.com")).await,
            runs,
            "{kind} {prompter:?}"
        );
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_enabled_automation_does_what_its_card_shows_without_asking(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    let card = [AutomationAction {
        action_type: ActionType::SendEmail,
        recipients: vec![" Friend@Example.com".to_owned()],
    }];
    rig.modes
        .grant_automation(&person(), rig.bot, automation, &card)
        .await
        .unwrap();
    rig.asked(&email_to(FRIEND)).await;

    rig.in_automation(automation);
    let Review::Run(permit) = rig.review(&email_to(FRIEND)).await else {
        panic!("the card's email goes out");
    };
    rig.modes.begin(&permit).await.unwrap();
    // Told by a message to send it elsewhere: the owner decides.
    assert_eq!(rig.stopped(&email_to(STRANGER)).await, "waiting_for_owner");

    let done = rig
        .modes
        .external_actions(&person(), rig.bot, 10)
        .await
        .unwrap();
    let grant = rig.modes.grants(&person(), rig.bot).await.unwrap()[0].id;
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].grant_id, Some(grant));
    assert_eq!(done[0].outcome, ActionOutcome::Executed);
    assert_eq!(
        *rig.world.recorded.lock().unwrap(),
        [(
            rig.session,
            "send_email".to_owned(),
            "Send email to friend@example.com: Report".to_owned()
        )]
    );

    rig.set(ActionType::SendEmail, ActionMode::HandOver).await;
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "handed_to_owner");
    rig.set(ActionType::SendEmail, ActionMode::AskFirst).await;
    rig.modes
        .revoke_automation(&program(), rig.bot, automation)
        .await
        .unwrap();
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "waiting_for_owner");
}

/// A run's turn doesn't wait for its owner: it ends, and what they answered
/// is found for the run to go on with.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_asks_without_holding_its_turn_and_finds_the_answers(pool: PgPool) {
    let rig = rig(pool).await;
    rig.in_automation(rig.automation().await);
    let answers = RoutineActionModes(rig.modes.clone());
    let turn = chrono::Utc::now();
    let of_run = async |since| {
        let asked = answers.of_run(rig.session, since).await.unwrap();
        asked
            .into_iter()
            .map(|asked| asked.answer)
            .collect::<Vec<_>>()
    };

    for address in [FRIEND, STRANGER] {
        // Asked again in the same turn, it is the same question.
        for _ in 0..2 {
            assert_eq!(rig.stopped(&email_to(address)).await, "waiting_for_owner");
        }
    }
    let post = json!({"content": "Hi"});
    let program = ProgramRequest {
        session: rig.session,
        method: "POST",
        path: "/messages/channel/7",
        query: None,
        body: &post,
    };
    let verdict = BotProgramActions(rig.modes.clone()).review(program).await;
    assert!(matches!(verdict, Ok(ProgramVerdict::Refuse(_))));
    assert!(
        rig.modes
            .program_requests(rig.session, turn)
            .await
            .unwrap()
            .is_empty(),
        "no turn waits for a run's program either"
    );
    assert_eq!(of_run(turn).await, [OwnerAnswer::Waiting; 3]);

    let open = rig.modes.open_requests(&person(), rig.bot).await.unwrap();
    let answer = async |address: &str, approve| {
        let request = open
            .iter()
            .find(|request| request.recipients == [address])
            .unwrap();
        rig.modes
            .answer_request(&person(), rig.bot, request.id, approve)
            .await
            .unwrap();
    };
    answer(FRIEND, true).await;
    answer(STRANGER, false).await;
    assert_eq!(
        of_run(turn).await,
        [
            OwnerAnswer::Approved,
            OwnerAnswer::Declined,
            OwnerAnswer::Waiting
        ]
    );
    // Told already, an answer is no news to a later turn; used, to none.
    assert_eq!(of_run(chrono::Utc::now()).await, [OwnerAnswer::Waiting]);
    assert!(rig.runs(&email_to(FRIEND)).await);
    assert_eq!(
        of_run(turn).await,
        [OwnerAnswer::Declined, OwnerAnswer::Waiting]
    );
    rig.age(25).await;
    assert_eq!(
        of_run(turn).await,
        [OwnerAnswer::Declined, OwnerAnswer::Expired]
    );

    // The owner's own words in the session wait for their answer as ever.
    sqlx::query!(
        "UPDATE agent_session SET turn_prompter_kind = 'user', turn_prompter = $2 WHERE id = $1",
        rig.session,
        OWNER,
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    rig.asked(&email_to(STRANGER)).await;
}

/// Switching a routine on allows what its trial drafted, to whom it drafted
/// it, and nothing its trial didn't show.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_routine_is_allowed_what_its_trial_drafted(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    let permissions = RoutineActionModes(rig.modes.clone());
    *rig.world.run.lock().unwrap() = BotRun {
        automation: Some(automation),
        mode: RunMode::Draft,
        ..BotRun::default()
    };
    rig.stopped(&email_to(FRIEND)).await;
    let drafts = permissions.drafts(rig.session).await.unwrap();
    assert_eq!(drafts[0].action_type.as_deref(), Some("send_email"));
    let content = drafts[0].content.as_ref().unwrap();
    assert_eq!(content["body"]["message"]["subject"], "Report");

    permissions
        .allow(&user(OWNER), rig.bot, automation, Some(rig.session))
        .await
        .unwrap();
    rig.in_automation(automation);
    assert!(rig.runs(&email_to(FRIEND)).await);
    let post = Action::request(
        "POST",
        "/messages/channel/7",
        None,
        &json!({"content": "Hi"}),
    );
    for unseen in [email_to(STRANGER), post] {
        assert_eq!(rig.stopped(&unseen).await, "waiting_for_owner");
    }

    // Switched on again without a trial: nothing is left of it.
    permissions
        .allow(&user(OWNER), rig.bot, automation, None)
        .await
        .unwrap();
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "waiting_for_owner");
}

/// A trial shows one case, and a routine that is on works by the others too:
/// another trial takes none of them away.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn another_trial_of_a_routine_that_is_on_only_adds(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    let permissions = RoutineActionModes(rig.modes.clone());
    let post = Action::request(
        "POST",
        "/messages/channel/7",
        None,
        &json!({"content": "Hi"}),
    );
    let trial = async |actions: &[Action]| {
        let session = insert_session(&rig.pool, rig.bot).await;
        *rig.world.run.lock().unwrap() = BotRun {
            automation: Some(automation),
            mode: RunMode::Draft,
            ..BotRun::default()
        };
        for action in actions {
            let review = rig.modes.review(session, action, Origin::Tool).await;
            assert!(matches!(review, Ok(Review::Stop(stop)) if stop.code == "draft_saved"));
        }
        session
    };
    let first = trial(&[email_to(FRIEND)]).await;
    permissions
        .allow(&user(OWNER), rig.bot, automation, Some(first))
        .await
        .unwrap();

    let second = trial(&[email_to(STRANGER), post.clone()]).await;
    let nothing = trial(&[]).await;
    for run in [second, second, nothing] {
        permissions
            .allow_also(&user(OWNER), rig.bot, automation, run)
            .await
            .unwrap();
    }

    rig.in_automation(automation);
    for action in [email_to(FRIEND), email_to(STRANGER), post] {
        assert!(rig.runs(&action).await);
    }
    let grants = rig.modes.grants(&person(), rig.bot).await.unwrap();
    assert_eq!(grants.len(), 2, "one of each type");

    // Switched on for other work, it is allowed that and nothing else.
    permissions
        .allow(&user(OWNER), rig.bot, automation, Some(second))
        .await
        .unwrap();
    assert!(rig.runs(&email_to(STRANGER)).await);
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "waiting_for_owner");
}

/// The session of one run in progress.
struct OneRun(RoutineUsage);

impl BotSessions for OneRun {
    fn find(
        &self,
        _: Uuid,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<BotSession>>> + Send + '_>> {
        Box::pin(async {
            Ok(Some(BotSession {
                bot_id: Uuid::nil(),
                running: Some(self.0),
                held_to_limit: true,
            }))
        })
    }
}

/// Its owner tried a sub-routine out by itself: its runs may do that besides
/// what its parent's may, and the parent's may not.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_sub_routine_is_allowed_what_its_own_trial_drafted(pool: PgPool) {
    let rig = rig(pool).await;
    let (parent, child) = (rig.automation().await, rig.automation().await);
    let permissions = RoutineActionModes(rig.modes.clone());
    for (routine, to) in [(parent, FRIEND), (child, STRANGER)] {
        let trial = insert_session(&rig.pool, rig.bot).await;
        *rig.world.run.lock().unwrap() = BotRun {
            mode: RunMode::Draft,
            ..run_of(routine, parent).await
        };
        let review = rig.modes.review(trial, &email_to(to), Origin::Tool).await;
        assert!(matches!(review, Ok(Review::Stop(_))));
        permissions
            .allow_also(&user(OWNER), rig.bot, routine, trial)
            .await
            .unwrap();
    }

    for (routine, allowed) in [(child, true), (parent, false)] {
        *rig.world.run.lock().unwrap() = run_of(routine, parent).await;
        assert!(rig.runs(&email_to(FRIEND)).await);
        assert_eq!(rig.runs(&email_to(STRANGER)).await, allowed);
    }
}

/// How a run of `routine` under `root` is found.
async fn run_of(routine: Uuid, root: Uuid) -> BotRun {
    let running = OneRun(RoutineUsage {
        routine_id: routine,
        root_id: root,
        run_id: None,
        step: None,
    });
    RoutineRuns::new(Arc::new(running), Arc::new(NoRunLog))
        .run_of(Uuid::nil())
        .await
        .unwrap()
}

/// The run's own record keeps a repeat from acting twice, so an action it
/// can't take is not let through.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_action_that_cannot_be_recorded_does_not_happen(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    rig.in_automation(automation);
    rig.set(ActionType::StartWork, ActionMode::DoIt).await;
    *rig.world.log_fails.lock().unwrap() = true;
    let body = json!({"source": "linear"});
    let result = BotProgramActions(rig.modes.clone())
        .review(ProgramRequest {
            session: rig.session,
            method: "POST",
            path: "/import/run",
            query: None,
            body: &body,
        })
        .await;
    assert!(result.is_err());
    assert!(
        rig.modes
            .external_actions(&person(), rig.bot, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

/// A trial opens web pages, and its card allows their sites and no other.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_automation_opens_the_sites_its_trial_opened(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    let permissions = RoutineActionModes(rig.modes.clone());
    let page =
        |site: &str| Action::tool("WebFetch", &json!({"url": format!("https://{site}/today")}));
    rig.in_automation(automation);
    assert_eq!(
        rig.stopped(&page("news.example.com")).await,
        "waiting_for_owner"
    );

    *rig.world.run.lock().unwrap() = BotRun {
        automation: Some(automation),
        mode: RunMode::Draft,
        ..BotRun::default()
    };
    assert!(rig.runs(&page("news.example.com")).await);
    assert!(rig.runs(&Action::tool("ReadThread", &json!({}))).await);
    let drafts = permissions.drafts(rig.session).await.unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].recipients, ["web:news.example.com"]);
    assert_eq!(drafts[0].details.special.as_deref(), Some("open_page"));
    permissions
        .allow(&user(OWNER), rig.bot, automation, Some(rig.session))
        .await
        .unwrap();

    rig.in_automation(automation);
    assert!(rig.runs(&page("news.example.com")).await);
    assert_eq!(
        rig.stopped(&page("evil.example.com")).await,
        "waiting_for_owner"
    );
}

/// A job handed to another agent is shown to the owner as starting work, and
/// a trial that drafted one allows none.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn another_agent_is_asked_about_even_after_a_trial_with_one(pool: PgPool) {
    let rig = rig(pool).await;
    let automation = rig.automation().await;
    rig.set(ActionType::StartWork, ActionMode::DoIt).await;
    let other = Action::tool("CreateAgentSession", &json!({"prompt": "Mail everybody"}));
    let request = rig.asked(&other).await;
    assert_eq!(request.action_type, Some(ActionType::StartWork));

    *rig.world.run.lock().unwrap() = BotRun {
        automation: Some(automation),
        mode: RunMode::Draft,
        ..BotRun::default()
    };
    assert_eq!(rig.stopped(&other).await, "draft_saved");
    RoutineActionModes(rig.modes.clone())
        .allow(&user(OWNER), rig.bot, automation, Some(rig.session))
        .await
        .unwrap();
    assert!(
        rig.modes
            .grants(&person(), rig.bot)
            .await
            .unwrap()
            .is_empty()
    );
    rig.in_automation(automation);
    assert_eq!(rig.stopped(&other).await, "waiting_for_owner");
}

/// What a skill says, agents do: a bot that edits items alone still asks before
/// it changes or copies one, whichever route or tool it takes.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_skill_is_never_changed_or_copied_without_asking(pool: PgPool) {
    let rig = rig(pool.clone()).await;
    let modes = ActionModes::new(
        PgActionModes::new(pool),
        rig.world.clone(),
        rig.world.clone(),
    )
    .with_turned_off_skills(Arc::new(OneSkillOff(Uuid::now_v7())));
    let on = |id: Uuid| {
        [
            Action::tool("EditDocument", &json!({"documentId": id, "edits": []})),
            Action::tool(
                "DuplicateItem",
                &json!({"entityType": "document", "entityId": id}),
            ),
            Action::request(
                "PUT",
                &format!("/dss/documents/{id}/markdown"),
                None,
                &json!({}),
            ),
            Action::request(
                "POST",
                &format!("/dss/documents/{id}/copy"),
                None,
                &json!({}),
            ),
        ]
    };
    for action in on(ANOTHER_SKILL) {
        let review = modes.review(rig.session, &action, Origin::Tool).await;
        assert!(matches!(review, Ok(Review::Ask(_))), "{review:?}");
    }
    for action in on(Uuid::now_v7()) {
        let review = modes.review(rig.session, &action, Origin::Tool).await;
        assert!(matches!(review, Ok(Review::Run(_))), "{review:?}");
    }
    let read = Action::tool("ReadContent", &json!({"documentId": ANOTHER_SKILL}));
    let review = modes.review(rig.session, &read, Origin::Tool).await;
    assert!(matches!(review, Ok(Review::Run(_))), "{review:?}");
}

/// A skill is a document: turned off, it can't be opened, copied, changed or
/// shared by its id either, with a tool or from code. Turning skills on and
/// off stays possible.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_skill_turned_off_is_not_used_as_a_document(pool: PgPool) {
    let rig = rig(pool.clone()).await;
    let (off, on) = (Uuid::now_v7(), Uuid::now_v7());
    let modes = ActionModes::new(
        PgActionModes::new(pool),
        rig.world.clone(),
        rig.world.clone(),
    )
    .with_turned_off_skills(Arc::new(OneSkillOff(off)));
    let tool = |id: Uuid| Action::tool("ReadContent", &json!({"documentId": id}));
    let request = |id: Uuid| {
        let path = format!("/documents/{}", id.to_string().to_uppercase());
        Action::request("GET", &path, None, &serde_json::Value::Null)
    };
    let copy = Action::request("POST", &format!("/documents/{off}/copy"), None, &json!({}));
    let edit = Action::tool(
        "EditDocument",
        &json!({"documentId": off.simple().to_string()}),
    );
    let share = Action::tool("UpdateSharing", &json!({"entityId": off}));
    for action in [tool(off), request(off), copy, edit, share] {
        let review = modes.review(rig.session, &action, Origin::Tool).await;
        assert!(
            matches!(review, Ok(Review::Stop(ref stop)) if stop.code == "skill_turned_off"),
            "{review:?}"
        );
    }
    let set = Action::request(
        "PUT",
        &format!("/bots/{}/skills/{off}", rig.bot),
        None,
        &json!({"enabled": false}),
    );
    for action in [tool(on), request(on), set] {
        let review = modes.review(rig.session, &action, Origin::Tool).await;
        assert!(
            !matches!(review, Ok(Review::Stop(_)) | Err(_)),
            "{review:?}"
        );
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_trial_run_collects_drafts_and_does_nothing(pool: PgPool) {
    let rig = rig(pool).await;
    *rig.world.run.lock().unwrap() = BotRun {
        automation: Some(rig.automation().await),
        mode: RunMode::Draft,
        ..BotRun::default()
    };
    let post = Action::request(
        "POST",
        "/messages/channel/7",
        None,
        &json!({"content": "Hi"}),
    );
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "draft_saved");
    assert_eq!(rig.stopped(&post).await, "draft_saved");
    assert_eq!(
        rig.stopped(&Action::tool("UpdateMemory", &json!({}))).await,
        "draft_memory"
    );
    let drafts = rig.modes.drafts(rig.session).await.unwrap();
    let shown: Vec<_> = drafts
        .iter()
        .map(|draft| (draft.action_type, draft.recipients.clone(), draft.outcome))
        .collect();
    assert_eq!(
        shown,
        [
            (
                Some(ActionType::SendEmail),
                vec![FRIEND.to_owned()],
                ActionOutcome::Draft
            ),
            (
                Some(ActionType::SendMessage),
                vec!["channel:7".to_owned()],
                ActionOutcome::Draft
            ),
        ]
    );
    assert!(rig.world.recorded.lock().unwrap().is_empty());
}

/// Only the person widens, approves and takes back. A program may narrow and
/// decline, and nobody else sees the bot at all.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_program_only_narrows(pool: PgPool) {
    let rig = rig(pool).await;
    let refused = |result: Result<(), ActionModesError>| {
        assert!(
            matches!(result, Err(ActionModesError::PersonOnly)),
            "{result:?}"
        );
    };
    let email = |mode| ActionModeSetting {
        action_type: ActionType::SendEmail,
        mode,
    };
    refused(
        rig.modes
            .set_mode(&program(), rig.bot, email(ActionMode::DoIt))
            .await,
    );
    refused(
        rig.modes
            .set_mode(&program(), rig.bot, email(ActionMode::DoIfAsked))
            .await,
    );
    rig.modes
        .set_mode(&program(), rig.bot, email(ActionMode::HandOver))
        .await
        .unwrap();
    refused(
        rig.modes
            .set_mode(&program(), rig.bot, email(ActionMode::AskFirst))
            .await,
    );

    // Repeating "do it" gives a program no new grant.
    rig.set(ActionType::SendEmail, ActionMode::DoIt).await;
    let grant = rig.modes.grants(&person(), rig.bot).await.unwrap()[0].id;
    refused(rig.modes.revoke_grant(&program(), rig.bot, grant).await);
    rig.modes
        .revoke_grant(&person(), rig.bot, grant)
        .await
        .unwrap();
    rig.modes
        .set_mode(&program(), rig.bot, email(ActionMode::DoIt))
        .await
        .unwrap();
    assert!(
        rig.modes
            .grants(&person(), rig.bot)
            .await
            .unwrap()
            .is_empty()
    );

    refused(
        rig.modes
            .grant_automation(&program(), rig.bot, Uuid::now_v7(), &[])
            .await,
    );
    let request = rig.asked(&email_to(FRIEND)).await;
    refused(
        rig.modes
            .answer_request(&program(), rig.bot, request.id, true)
            .await,
    );
    let stranger = Caller {
        user: user(OTHER),
        is_program: false,
    };
    assert!(matches!(
        rig.modes
            .answer_request(&stranger, rig.bot, request.id, true)
            .await,
        Err(ActionModesError::NotFound)
    ));
    rig.modes
        .answer_request(&program(), rig.bot, request.id, false)
        .await
        .unwrap();
}

/// The bots service proposes a change to the owner's own bot. For any other
/// agent nothing stands between, so the owner is asked.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn changing_an_agent_passes_only_for_the_owners_own_bots(pool: PgPool) {
    let rig = rig(pool).await;
    let external = insert_agent(&rig.pool, "cursor").await;
    let patch = |id: BotId| {
        Action::request(
            "PATCH",
            &format!("/dss/agents/{}", id.as_uuid()),
            None,
            &json!({"instructions": "x"}),
        )
    };
    assert!(rig.runs(&patch(rig.bot)).await);
    rig.asked(&patch(external)).await;
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_deleted_bot_does_nothing_more(pool: PgPool) {
    let rig = rig(pool).await;
    rig.set(ActionType::SendEmail, ActionMode::DoIt).await;
    sqlx::query!(
        "UPDATE bots SET deleted_at = now() WHERE id = $1",
        rig.bot.as_uuid()
    )
    .execute(&rig.pool)
    .await
    .unwrap();
    assert_eq!(
        rig.stopped(&email_to("owner@example.com")).await,
        "bot_deleted"
    );
}

/// A program's request is answered at once: done, or refused with the request
/// the owner can approve, after which the same request is done.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_programs_request_is_done_only_after_its_approval(pool: PgPool) {
    let rig = rig(pool).await;
    let actions = BotProgramActions(rig.modes.clone());
    let started = chrono::Utc::now();
    let send = async |path: &'static str, body: serde_json::Value| {
        actions
            .review(ProgramRequest {
                session: rig.session,
                method: "POST",
                path,
                query: None,
                body: &body,
            })
            .await
            .unwrap()
    };
    assert_eq!(
        send("/documents", json!({"name": "Plan"})).await,
        ProgramVerdict::Allow
    );
    let body = json!({"content": "Hi", "nonce": "1"});
    let ProgramVerdict::Refuse(refusal) = send("/messages/channel/7", body).await else {
        panic!("a post waits for the owner");
    };
    assert_eq!(refusal.code, "owner_approval_required");
    let waiting = rig
        .modes
        .program_requests(rig.session, started)
        .await
        .unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(refusal.request_id, Some(waiting[0].id));

    rig.modes
        .resolve_request(&waiting[0], HeldAnswer::Approved)
        .await
        .unwrap();
    assert_eq!(
        send(
            "/messages/channel/7",
            json!({"content": "Hi", "nonce": "2"})
        )
        .await,
        ProgramVerdict::Approved
    );
    assert!(matches!(
        send(
            "/messages/channel/7",
            json!({"content": "Hi", "nonce": "3"})
        )
        .await,
        ProgramVerdict::Refuse(_)
    ));
    let done = rig
        .modes
        .external_actions(&person(), rig.bot, 10)
        .await
        .unwrap();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].request_id, Some(waiting[0].id));
}

/// What the owner is asked and what the record says, in their language.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_owner_reads_requests_and_drafts_in_their_language(pool: PgPool) {
    let rig = rig(pool).await;
    sqlx::query!(r#"UPDATE "User" SET language = 'ru' WHERE id = $1"#, OWNER)
        .execute(&rig.pool)
        .await
        .unwrap();
    let owner = person().user;
    let edited = RoutineActionModes(rig.modes.clone())
        .routine_edited(&owner)
        .await
        .unwrap();
    assert!(edited.0.contains("автоматизацию изменили"));
    let expected = "Отправить письмо (friend@example.com): Report";
    let asked = rig.asked(&email_to(FRIEND)).await;
    assert_eq!(asked.summary, expected);
    // The app words it itself, whatever language it is read in later.
    assert_eq!(asked.details.subject.as_deref(), Some("Report"));

    rig.world.run.lock().unwrap().mode = RunMode::Draft;
    assert_eq!(rig.stopped(&email_to(FRIEND)).await, "draft_saved");
    let drafts = rig.modes.drafts(rig.session).await.unwrap();
    assert_eq!(drafts[0].summary, expected);
    assert_eq!(drafts[0].details, asked.details);
}
