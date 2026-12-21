use std::sync::Mutex;

use ai_admission::bot_limit::{BotLimitReached, BotLimits, LimitDay, LimitNotice};
use ai_admission::bot_runs::in_session;
use ai_admission::pg_bot_limits::{LimitScope, PgBotLimits, store_size};
use ai_usage_core::FallbackTokenRates;
use ai_usage_outbound::PgBotSpend;
use chrono::DateTime;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::generate_uuid_v7;
use scheduled_action_core::bot_limits::{BotLimitGate, BotLimitNotices};
use scheduled_action_core::models::ScheduledAction;
use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::run_lifecycle::{NewRun, RunKey, RunLog, RunStatus};
use scheduled_action_core::sponsorship::{
    RepositorySponsorshipGate, ScheduledSponsorshipGate, SponsorshipDenied,
};

use super::*;
use crate::pg_bot_routines::PgBotRoutines;
use crate::pg_bot_routines::test::{bots_routine, insert_agent};
use crate::pg_run_log::PgRunLog;
use crate::pg_scheduled_action_repo::test::{
    USER_A, USER_B, insert_user, sample_action, test_repo, user_owner,
};
use crate::pg_sponsorship_repo::PgSponsorshipRepo;

const DOLLAR: i64 = 1_000_000;

#[derive(Default)]
struct Told {
    spent: Mutex<Vec<Vec<String>>>,
    heard: tokio::sync::Notify,
}

#[async_trait::async_trait]
impl BotLimitNotices for Told {
    async fn send(
        &self,
        _: &RoxUserIdStr<'static>,
        notice: LimitNotice,
        _: &LimitDay,
        stopped: &[LimitedRoutine],
    ) -> Result<()> {
        if notice == LimitNotice::Spent {
            let names = stopped.iter().map(|routine| routine.name.clone()).collect();
            self.spent.lock().unwrap().push(names);
            self.heard.notify_one();
        }
        Ok(())
    }
}

struct Fixture {
    pool: PgPool,
    bot: BotId,
    told: Arc<Told>,
}

async fn fixture(pool: PgPool) -> Fixture {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    Fixture {
        pool,
        bot,
        told: Arc::default(),
    }
}

impl Fixture {
    /// What one instance of the service holds.
    fn keeper(&self) -> Arc<BotLimitKeeper> {
        let rates = FallbackTokenRates {
            input: 5.0,
            output: 25.0,
            cache_read: 0.5,
            cache_write: 6.25,
        };
        let spend = PgBotSpend::new(self.pool.clone(), rates);
        Arc::new(BotLimitKeeper::new(
            BotLimits::new(Arc::new(PgBotLimits::new(self.pool.clone(), spend))),
            Arc::new(PgBotRunLedger::new(self.pool.clone())),
            Arc::new(PgBotRoutines::new(self.pool.clone())),
            self.told.clone(),
        ))
    }

    fn gate(&self) -> BotLimitGate {
        let repo = Arc::new(test_repo(self.pool.clone()));
        let sponsorship = PgSponsorshipRepo::new(self.pool.clone(), repo);
        BotLimitGate::new(
            Arc::new(RepositorySponsorshipGate::new(Arc::new(sponsorship))),
            self.keeper(),
        )
    }

    async fn routine(&self) -> ScheduledAction {
        bots_routine(&self.pool, USER_A, self.bot, &[]).await
    }

    async fn start(&self, routine: &ScheduledAction, at: DateTime<Utc>) -> Uuid {
        let run_id = generate_uuid_v7();
        let run = NewRun {
            action_id: routine.id.unwrap(),
            key: RunKey::Manual(run_id),
            run_id,
            started_at: at,
            dry_run: None,
        };
        PgRunLog::new(self.pool.clone()).begin(run).await.unwrap();
        run_id
    }

    async fn finish(&self, run: Uuid) {
        PgRunLog::new(self.pool.clone())
            .finish(run, RunStatus::Completed, Utc::now())
            .await
            .unwrap();
    }

    async fn spend(&self, run: Uuid, dollars: f32) {
        sqlx::query!(
            r#"INSERT INTO ai_usage
                   (id, feature, user_id, model, input_tokens, output_tokens, total,
                    bot_id, routine_run_id)
               VALUES ($1, 'bot_background', $2, 'model', 1, 1, $3, $4, $5)"#,
            generate_uuid_v7(),
            USER_A,
            dollars,
            self.bot.as_uuid(),
            run,
        )
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn set_limit(&self, micros: i64) {
        let mut conn = self.pool.acquire().await.unwrap();
        store_size(
            &mut conn,
            &LimitScope::User(user(USER_A)),
            Some(micros),
            generate_uuid_v7(),
        )
        .await
        .unwrap();
    }

    async fn reserved(&self, run: Uuid) -> Option<i64> {
        let ledger = PgBotRunLedger::new(self.pool.clone());
        ledger.reserved(run).await.unwrap()
    }

    async fn stored(&self, routine: &ScheduledAction) -> ScheduledAction {
        test_repo(self.pool.clone())
            .get_action(&routine.id.unwrap())
            .await
            .unwrap()
            .unwrap()
    }
}

fn user(id: &'static str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn runs_that_start_together_on_two_instances_share_the_limit(pool: PgPool) {
    let f = fixture(pool).await;
    f.set_limit(12 * DOLLAR).await;
    let instances = [f.gate(), f.gate()];
    let mut starting = Vec::new();
    for n in 0..4 {
        let routine = f.routine().await;
        starting.push((n % 2, f.start(&routine, Utc::now()).await, routine));
    }

    let admitted = futures::future::join_all(
        starting
            .iter()
            .map(|(instance, _, routine)| instances[*instance].authorize_paid_send(routine, None)),
    )
    .await;

    let mut set_aside = Vec::new();
    for (_, run, _) in &starting {
        set_aside.extend(f.reserved(*run).await);
    }
    set_aside.sort_unstable();
    assert_eq!(set_aside, [2 * DOLLAR, 5 * DOLLAR, 5 * DOLLAR]);
    let refused: Vec<_> = admitted.into_iter().filter_map(Result::err).collect();
    assert_eq!(refused.len(), 1);
    assert!(matches!(
        refused[0].downcast_ref(),
        Some(BotLimitReached::Reserved)
    ));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_holds_its_share_until_it_ends_or_its_time_is_over(pool: PgPool) {
    let f = fixture(pool).await;
    f.set_limit(5 * DOLLAR).await;
    let ledger = PgBotRunLedger::new(f.pool.clone());
    let gate = f.gate();
    let (first, second) = (f.routine().await, f.routine().await);
    let running = f.start(&first, Utc::now()).await;
    assert!(!ledger.is_admitted(running).await.unwrap());
    gate.authorize_paid_send(&first, None).await.unwrap();
    assert!(ledger.is_admitted(running).await.unwrap());

    let waiting = f.start(&second, Utc::now()).await;
    assert!(gate.authorize_paid_send(&second, None).await.is_err());
    f.spend(running, 1.5).await;
    f.finish(running).await;
    assert!(!ledger.is_admitted(running).await.unwrap());
    gate.authorize_paid_send(&second, None).await.unwrap();
    assert_eq!(f.reserved(waiting).await, Some(3_500_000));

    // Its process died: it holds nothing once it can't be running.
    sqlx::query!(
        "UPDATE scheduled_action_run SET started_at = $2 WHERE run_id = $1",
        waiting,
        Utc::now() - MAX_ACTION_TIME,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let next = f.start(&first, Utc::now()).await;
    gate.authorize_paid_send(&first, None).await.unwrap();
    assert_eq!(f.reserved(next).await, Some(3_500_000));
}

/// Time in a browser is set aside from the same day as runs, and only what of
/// it isn't recorded yet. A working run's own browser is within its share.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_browser_and_a_run_share_the_limit(pool: PgPool) {
    let f = fixture(pool).await;
    f.set_limit(DOLLAR).await;
    let browser = async |run: Option<Uuid>| {
        let id = generate_uuid_v7();
        sqlx::query!(
            r#"INSERT INTO bot_browser_sessions
                   (id, bot_id, user_id, agent_session_id, run_id, price_per_hour_micros)
               VALUES ($1, $2, $3, $1, $4, 90000)"#,
            id,
            f.bot.as_uuid(),
            USER_A,
            run,
        )
        .execute(&f.pool)
        .await
        .unwrap();
        id
    };
    let keeper = f.keeper();
    let talk = browser(None).await;
    let set_aside = keeper.admit_browser(talk, None, 400_000).await.unwrap();
    assert_eq!(set_aside, 400_000);
    sqlx::query!(
        "UPDATE bot_browser_sessions SET charged_micros = 100000 WHERE id = $1",
        talk,
    )
    .execute(&f.pool)
    .await
    .unwrap();

    let (first, second) = (f.routine().await, f.routine().await);
    let run = f.start(&first, Utc::now()).await;
    f.gate().authorize_paid_send(&first, None).await.unwrap();
    assert_eq!(f.reserved(run).await, Some(700_000));
    let own = browser(Some(run)).await;
    let set_aside = keeper.admit_browser(own, Some(run), 180_000).await.unwrap();
    assert_eq!(set_aside, 180_000);
    // Another of the same run gets what neither the run spent nor the first
    // may still use.
    f.spend(run, 0.5).await;
    let second_own = browser(Some(run)).await;
    let set_aside = keeper
        .admit_browser(second_own, Some(run), 180_000)
        .await
        .unwrap();
    assert_eq!(set_aside, 20_000);
    sqlx::query!(
        "UPDATE bot_browser_sessions SET finished_at = now() WHERE id = $1",
        second_own,
    )
    .execute(&f.pool)
    .await
    .unwrap();

    // Its run is over and the browser isn't: it holds its share by itself.
    f.finish(run).await;
    sqlx::query!(
        "UPDATE bot_browser_sessions SET finished_at = now() WHERE id = $1",
        talk,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let next = f.start(&second, Utc::now()).await;
    f.gate().authorize_paid_send(&second, None).await.unwrap();
    // Of the dollar the first run spent half, and its browser may use 180,000.
    assert_eq!(f.reserved(next).await, Some(320_000));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_repeat_of_a_firing_whose_attempt_died_is_admitted_anew(pool: PgPool) {
    let f = fixture(pool).await;
    let routine = f.routine().await;
    let log = PgRunLog::new(f.pool.clone());
    let key = RunKey::Planned(Utc::now());
    let begin = async || {
        let run_id = generate_uuid_v7();
        let run = NewRun {
            action_id: routine.id.unwrap(),
            key,
            run_id,
            started_at: Utc::now(),
            dry_run: None,
        };
        log.begin(run).await.unwrap();
        run_id
    };
    let died = begin().await;
    f.gate().authorize_paid_send(&routine, None).await.unwrap();
    f.spend(died, 50.0).await;

    let repeat = begin().await;

    assert!(f.gate().authorize_paid_send(&routine, None).await.is_err());
    assert_eq!(f.reserved(repeat).await, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_gate_never_switches_a_bots_routine_off(pool: PgPool) {
    let f = fixture(pool).await;
    let paid = serde_json::json!({"steps": [{
        "type": "agent",
        "agent": {"bot_id": f.bot},
        "instructions": "Summarize",
    }]});
    let routine = f.routine().await;
    sqlx::query!(
        "UPDATE scheduled_action SET task = $2 WHERE id = $1",
        routine.id.unwrap(),
        paid,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let routine = f.stored(&routine).await;
    let run = f.start(&routine, Utc::now()).await;
    let gate = f.gate();
    assert!(
        gate.authorize_queue_start(&routine)
            .await
            .unwrap()
            .is_none()
    );
    gate.authorize_paid_send(&routine, None).await.unwrap();
    f.finish(run).await;

    // Many caps' worth later it still needs no one's consent.
    for _ in 0..2 {
        let run = f.start(&routine, Utc::now()).await;
        gate.authorize_paid_send(&routine, None).await.unwrap();
        f.spend(run, 5.0).await;
        f.finish(run).await;
    }
    gate.authorize_queue_start(&routine).await.unwrap();
    assert!(f.stored(&routine).await.enabled);

    // Not even when it is taken for an ordinary one, which is refused.
    let taken_for_ordinary = ScheduledAction {
        bot: None,
        ..routine.clone()
    };
    let refused = gate.authorize_queue_start(&taken_for_ordinary).await;
    assert!(refused.unwrap_err().is::<SponsorshipDenied>());
    assert!(f.stored(&routine).await.enabled);

    let ordinary = test_repo(f.pool.clone())
        .create_action(
            ScheduledAction {
                task: paid,
                ..sample_action(user_owner(USER_A), "ordinary")
            },
            None,
        )
        .await
        .unwrap();
    let refused = gate.authorize_queue_start(&ordinary).await;
    assert!(refused.unwrap_err().is::<SponsorshipDenied>());
    assert!(!f.stored(&ordinary).await.enabled);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_run_of_the_owners_personal_bot_is_admitted(pool: PgPool) {
    let f = fixture(pool).await;
    insert_user(&f.pool, USER_B).await;
    let coder = insert_agent(&f.pool, USER_A, "coder", "claude-code").await;
    let theirs = insert_agent(&f.pool, USER_B, "mail", "in-memory").await;

    for bot in [coder, theirs] {
        let routine = bots_routine(&f.pool, USER_A, bot, &[]).await;
        let run = f.start(&routine, Utc::now()).await;
        assert!(f.gate().authorize_paid_send(&routine, None).await.is_err());
        assert_eq!(f.reserved(run).await, None);
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn completed_runs_tell_what_the_next_may_cost(pool: PgPool) {
    let f = fixture(pool).await;
    let routine = f.routine().await;
    let id = routine.id.unwrap();
    let keeper = f.keeper();
    assert_eq!(keeper.run_costs(&user(USER_A), id).await.unwrap(), None);

    for dollars in [0.5, 2.0, 0.25] {
        let run = f.start(&routine, Utc::now()).await;
        f.spend(run, dollars).await;
        f.finish(run).await;
    }
    let running = f.start(&routine, Utc::now()).await;
    f.spend(running, 9.0).await;

    let costs = keeper.run_costs(&user(USER_A), id).await.unwrap().unwrap();
    assert_eq!((costs.samples, costs.median_micros), (3, 500_000));
    assert_eq!(
        (costs.lowest_micros, costs.highest_micros),
        (250_000, 2_000_000)
    );
    assert_eq!(keeper.run_costs(&user(USER_B), id).await.unwrap(), None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_limit_an_admin_changes_stops_and_resumes_automations(pool: PgPool) {
    let f = fixture(pool).await;
    let routine = f.routine().await;
    let run = f.start(&routine, Utc::now()).await;
    f.spend(run, 6.0).await;
    f.finish(run).await;
    let tracker = TaskTracker::new();
    let stop = CancellationToken::new();
    listen_for_limit_changes(f.pool.clone(), f.keeper(), &tracker, stop.clone());

    f.set_limit(5 * DOLLAR).await;
    f.told.heard.notified().await;
    let blocked = f.stored(&routine).await.bot.unwrap().block_reasons;
    assert_eq!(blocked, [BlockReason::DailyLimit]);
    let told = f.told.spent.lock().unwrap().clone();
    assert_eq!(told, [[routine.name.clone()]]);
    stop.cancel();
    tracker.close();
    tracker.wait().await;

    // Its firings while it was stopped stay missed.
    let missed = Utc::now() - chrono::Duration::hours(30);
    sqlx::query!(
        "UPDATE scheduled_action SET next_run_at = $2 WHERE id = $1",
        routine.id.unwrap(),
        missed,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    f.set_limit(50 * DOLLAR).await;
    f.keeper().review_owners(true).await.unwrap();
    let resumed = f.stored(&routine).await;
    assert!(resumed.bot.unwrap().block_reasons.is_empty());
    assert!(resumed.next_run_at.unwrap() > Utc::now());
}

/// A chat allowance that is used up.
struct Exhausted;

impl AiAdmissionService for Exhausted {
    fn admit<'a>(
        &'a self,
        _: &'a RoxUserIdStr<'_>,
        _: ai_usage_core::AiFeature,
    ) -> ai_billing_core::AdmissionFuture<'a> {
        use ai_billing_core::{AiAdmissionError, DenyReason};
        Box::pin(async { Err(AiAdmissionError::Denied(DenyReason::AllowanceExhausted)) })
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_exhausted_allowance_stops_conversations_but_no_admitted_run(pool: PgPool) {
    let f = fixture(pool).await;
    let routine = f.routine().await;
    let run = f.start(&routine, Utc::now()).await;
    let admission = admission_with_bot_runs(f.pool.clone(), Arc::new(Exhausted));
    let owner = user(USER_A);
    let turn = async |session| {
        let feature = ai_usage_core::AiFeature::AgentSession;
        in_session(session, async { admission.admit(&owner, feature).await }).await
    };

    assert!(turn(run).await.is_err(), "not admitted by the limit yet");
    f.gate().authorize_paid_send(&routine, None).await.unwrap();
    turn(run).await.unwrap();
    assert!(turn(generate_uuid_v7()).await.is_err());
    // Chatting on in the run's session is a conversation.
    f.finish(run).await;
    assert!(turn(run).await.is_err());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_bots_code_spends_under_the_daily_limit_and_any_other_needs_consent(pool: PgPool) {
    use crate::pg_scheduled_action_repo::test::NoBots;
    use agent_attribution::context::RoutineRun;
    use ai_billing_core::{AiAdmissionError, DenyReason};
    use entity_registry_core::OwnerGrantPolicy;
    use entity_registry_db_utils::OwnedEntityRegistrar;

    let f = fixture(pool).await;
    let repo = test_repo(f.pool.clone());
    let consents = crate::pg_sponsorship_repo::pg_routine_consents(
        f.pool.clone(),
        OwnedEntityRegistrar::new(OwnerGrantPolicy::new(NoBots)),
    );
    let step = |routine: &ScheduledAction, run_id| RoutineRun {
        routine_id: routine.id.unwrap(),
        run_id,
        root_id: routine.id.unwrap(),
        step: Some(0),
    };

    let bots = f.routine().await;
    let run = f.start(&bots, Utc::now()).await;
    assert_eq!(consents.check(step(&bots, run)).await, Ok(()));
    assert!(f.stored(&bots).await.enabled);
    f.spend(run, 1_000.0).await;
    assert_eq!(
        consents.check(step(&bots, run)).await,
        Err(AiAdmissionError::Denied(DenyReason::OverageLimitReached))
    );

    let other = repo
        .create_action(sample_action(user_owner(USER_A), "Digest"), None)
        .await
        .unwrap();
    let run = f.start(&other, Utc::now()).await;
    assert_eq!(
        consents.check(step(&other, run)).await,
        Err(AiAdmissionError::RoutineConsent)
    );
}
