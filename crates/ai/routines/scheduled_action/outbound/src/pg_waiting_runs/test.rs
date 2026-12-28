use std::sync::Arc;

use ai_admission::bot_runs::AdmittedRuns as _;
use ai_usage_core::BotSessions as _;
use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::generate_uuid_v7;
use serde_json::json;

use super::*;
use crate::PgBotSessions;
use crate::pg_bot_routines::test::{bots_routine, insert_agent};
use crate::pg_bot_run_ledger::PgBotRunLedger;
use crate::pg_run_log::PgRunLog;
use crate::pg_run_stops::PgStopRelay;
use crate::pg_scheduled_action_repo::test::{USER_A, insert_user, test_repo};
use scheduled_action_core::event_runs::ClaimToken;
use scheduled_action_core::models::RunStart;
use scheduled_action_core::ports::ScheduledActionRepo;
use scheduled_action_core::run_lifecycle::{BeginRun, NewRun, RunKey, RunLog};
use scheduled_action_core::run_stops::RunStops;

struct Fixture {
    pool: PgPool,
    runs: PgWaitingRuns,
    routine: Uuid,
    bot: Uuid,
}

async fn fixture(pool: PgPool) -> Fixture {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let routine = bots_routine(&pool, USER_A, bot, &[]).await.id.unwrap();
    Fixture {
        runs: PgWaitingRuns::new(pool.clone()),
        pool,
        routine,
        bot: bot.as_uuid(),
    }
}

impl Fixture {
    /// A run in progress, started `age` ago, with its session.
    async fn start(&self, age: Duration) -> Uuid {
        let repo = test_repo(self.pool.clone());
        let routine = repo.get_action(&self.routine).await.unwrap().unwrap();
        let token = repo
            .claim_action(
                &self.routine,
                routine.configuration_revision,
                routine.next_run_at,
            )
            .await
            .unwrap();
        let run_id = token.as_uuid();
        let started_at = Utc::now() - age;
        let begun = PgRunLog::new(self.pool.clone())
            .begin(NewRun {
                action_id: self.routine,
                key: RunKey::Manual(run_id),
                run_id,
                started_at,
                dry_run: None,
            })
            .await
            .unwrap();
        assert_eq!(begun, BeginRun::Started);
        let source = generate_uuid_v7();
        sqlx::query!(
            r#"INSERT INTO agent_session_source (id, kind, routine_id, routine_firing)
               VALUES ($1, 'routine', $2, 'manual')"#,
            source,
            self.routine,
        )
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO agent_session
                   (id, owner_id, bot_id, model, harness, workspace, for_warming, source_id, created_at)
               VALUES ($1, $2, $3, 'test-model', 'in-memory', '', false, $4, $5)"#,
            run_id,
            USER_A,
            self.bot,
            source,
            started_at,
        )
        .execute(&self.pool)
        .await
        .unwrap();
        run_id
    }

    async fn wait(&self, run_id: Uuid, until: DateTime<Utc>) {
        self.runs
            .wait(WaitingRun {
                run_id,
                action_id: self.routine,
                until,
                so_far: so_far(),
            })
            .await
            .unwrap();
    }

    /// Something `run` asked its owner, answered as `status` just now.
    async fn asked(&self, run: Uuid, status: &str) -> Uuid {
        let id = generate_uuid_v7();
        sqlx::query!(
            r#"INSERT INTO bot_action_requests
                   (id, bot_id, user_id, agent_session_id, operation, summary, content, digest,
                    from_program, status, created_at, expires_at, answered_at)
               VALUES ($1, $2, $3, $4, 'SendEmail', 'Send email', '{}', '', false, $5, now(),
                       now() + interval '1 day', CASE WHEN $5 <> 'pending' THEN now() END)"#,
            id,
            self.bot,
            USER_A,
            run,
            status,
        )
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn due(&self) -> Vec<Uuid> {
        self.runs.due(Utc::now(), 10).await.unwrap()
    }

    /// Whether another run of the routine can start `later` from now.
    async fn slot_is_free(&self, later: Duration) -> bool {
        sqlx::query_scalar!(
            r#"SELECT claimed < $2 AS "free!" FROM scheduled_action WHERE id = $1"#,
            self.routine,
            Utc::now() + later - MAX_ACTION_TIME,
        )
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

/// A run whose code read something before its agent asked. Postgres can't hold
/// the NUL in it.
fn so_far() -> RunSoFar {
    serde_json::from_value(json!({
        "info": { "at": Utc::now(), "started_by": { "kind": "manual", "by": USER_A } },
        "steps": [{ "path": "0", "kind": "code", "output": { "subject": "a\u{0}b" } }],
        "code_context": { "run": { "id": "first" } },
    }))
    .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_waiting_run_keeps_its_slot_for_the_day_and_is_taken_up_once(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    f.asked(run, "pending").await;
    f.wait(run, Utc::now() + Duration::hours(24)).await;

    // A run that works loses its slot after its time limit; this one doesn't.
    assert!(!f.slot_is_free(Duration::hours(23)).await);
    assert!(f.slot_is_free(Duration::hours(25)).await);
    let routine = test_repo(f.pool.clone())
        .get_action(&f.routine)
        .await
        .unwrap()
        .unwrap();
    assert!(
        test_repo(f.pool.clone())
            .claim_action(
                &f.routine,
                routine.configuration_revision,
                routine.next_run_at
            )
            .await
            .is_err()
    );
    assert!(f.due().await.is_empty(), "nobody answered yet");

    f.asked(run, "approved").await;
    assert_eq!(f.due().await, [run]);
    let now = Utc::now();
    let taken = f.runs.take(run, now).await.unwrap().unwrap();
    assert_eq!(taken.action.id, Some(f.routine));
    assert_eq!(taken.agent.map(|agent| agent.as_uuid()), Some(f.bot));
    assert!(taken.turn_started_at < now && !taken.stop_requested);
    assert!(matches!(
        taken.so_far.info.unwrap().started_by,
        RunStart::Manual { .. }
    ));
    let steps = serde_json::to_value(&taken.so_far.steps).unwrap();
    assert_eq!(steps[0]["path"], "0");
    assert_eq!(steps[0]["output"], json!({ "subject": "a\u{fffd}b" }));
    assert_eq!(taken.so_far.code_context.unwrap()["run"]["id"], "first");
    // Whoever took it may die now: nobody goes on with it, so nothing it did
    // is done twice.
    assert!(f.runs.take(run, now).await.unwrap().is_none());
    assert!(f.due().await.is_empty());

    // It has a run's time again, and what it was told is no news later.
    assert!(!f.slot_is_free(Duration::minutes(19)).await);
    assert!(f.slot_is_free(Duration::minutes(21)).await);
    f.wait(run, now + Duration::hours(24)).await;
    assert!(f.due().await.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_wait_is_over_when_time_runs_out_or_the_owner_ends_it(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    let request = f.asked(run, "pending").await;
    f.wait(run, Utc::now() + Duration::hours(24)).await;
    assert!(f.due().await.is_empty());

    assert_eq!(
        f.runs
            .due(Utc::now() + Duration::hours(24), 10)
            .await
            .unwrap(),
        [run]
    );

    sqlx::query!(
        "UPDATE scheduled_action SET block_reasons = '{bot_paused}' WHERE id = $1",
        f.routine
    )
    .execute(&f.pool)
    .await
    .unwrap();
    assert_eq!(f.due().await, [run]);
    sqlx::query!(
        "UPDATE scheduled_action SET block_reasons = '{}' WHERE id = $1",
        f.routine
    )
    .execute(&f.pool)
    .await
    .unwrap();
    assert!(f.due().await.is_empty());

    // Withdrawn, as a pause withdraws what a bot asked.
    sqlx::query!(
        "UPDATE bot_action_requests SET status = 'cancelled' WHERE id = $1",
        request
    )
    .execute(&f.pool)
    .await
    .unwrap();
    assert_eq!(f.due().await, [run]);
    sqlx::query!(
        "UPDATE bot_action_requests SET status = 'pending' WHERE id = $1",
        request
    )
    .execute(&f.pool)
    .await
    .unwrap();

    RunStops::new(Some(Arc::new(PgStopRelay::new(f.pool.clone()))))
        .request(run)
        .await
        .unwrap();
    assert_eq!(f.due().await, [run]);
    let taken = f.runs.take(run, Utc::now()).await.unwrap().unwrap();
    assert!(taken.stop_requested);
}

/// A run that asked for help in its browser goes on when its owner is done
/// there, and hears of it once.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_waits_for_its_owner_at_its_browser(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    let browser = generate_uuid_v7();
    sqlx::query!(
        r#"INSERT INTO bot_browser_sessions
               (id, bot_id, user_id, agent_session_id, price_per_hour_micros)
           VALUES ($1, $2, $3, $4, 90000)"#,
        browser,
        f.bot,
        USER_A,
        run,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO bot_browser_requests (id, browser_id, agent_session_id, site)
           VALUES ('request-1', $1, $2, 'example.com')"#,
        browser,
        run,
    )
    .execute(&f.pool)
    .await
    .unwrap();
    f.wait(run, Utc::now() + Duration::minutes(95)).await;
    assert!(f.due().await.is_empty());

    sqlx::query!("UPDATE bot_browser_requests SET status = 'completed', ended_at = now()")
        .execute(&f.pool)
        .await
        .unwrap();
    assert_eq!(f.due().await, [run]);

    // It asked for something else to approve since: the browser is old news.
    f.runs.take(run, Utc::now()).await.unwrap().unwrap();
    f.asked(run, "pending").await;
    f.wait(run, Utc::now() + Duration::hours(24)).await;
    assert!(f.due().await.is_empty());
}

/// What the bot does after a long wait is still its automation's: the grant
/// from its card applies and the daily limit pays.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_taken_up_hours_later_is_still_its_routines(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::hours(5)).await;
    let sessions = PgBotSessions::new(f.pool.clone());
    let running = async || sessions.find(run).await.unwrap().unwrap().running;
    assert_eq!(running().await, None);

    f.wait(run, Utc::now() + Duration::hours(1)).await;
    f.runs.take(run, Utc::now()).await.unwrap().unwrap();

    assert_eq!(running().await.unwrap().routine_id, f.routine);
}

/// While it waits its owner may talk in its session, which their chat
/// allowance pays for. What its last turn spent is recorded a little later and
/// is still the run's.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn talk_in_a_waiting_runs_session_is_no_background_work(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    sqlx::query!(
        "UPDATE scheduled_action_run SET reserved_micros = 5000000 WHERE run_id = $1",
        run
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let ledger = PgBotRunLedger::new(f.pool.clone());
    let sessions = PgBotSessions::new(f.pool.clone());
    let in_background = async || {
        let running = sessions.find(run).await.unwrap().unwrap().running;
        (ledger.is_admitted(run).await.unwrap(), running.is_some())
    };
    assert_eq!(in_background().await, (true, true));
    let prompted_by = async |kind: &str, user: Option<&str>| {
        sqlx::query!(
            "UPDATE agent_session SET turn_prompter_kind = $2, turn_prompter = $3 WHERE id = $1",
            run,
            kind,
            user,
        )
        .execute(&f.pool)
        .await
        .unwrap();
    };
    prompted_by("program", Some(USER_A)).await;

    f.wait(run, Utc::now() + Duration::hours(1)).await;
    assert_eq!(in_background().await, (false, true), "recorded late");
    prompted_by("user", Some(USER_A)).await;
    assert_eq!(in_background().await, (false, false), "its owner talks");
    prompted_by("program", Some(USER_A)).await;
    sqlx::query!(
        "UPDATE scheduled_action_run SET waiting_since = now() - interval '1 minute' WHERE run_id = $1",
        run
    )
    .execute(&f.pool)
    .await
    .unwrap();
    assert_eq!(in_background().await, (false, false));

    f.runs.take(run, Utc::now()).await.unwrap().unwrap();
    assert_eq!(in_background().await, (true, true));
}

/// Its routine was claimed again, or its event given up: nothing else closes
/// the record, and it would hold a place in every pass.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_waiting_run_whose_claim_is_gone_is_closed_when_it_comes_up(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    f.wait(run, Utc::now()).await;
    sqlx::query!(
        "UPDATE scheduled_action SET claimed = NULL, claim_token = NULL WHERE id = $1",
        f.routine
    )
    .execute(&f.pool)
    .await
    .unwrap();
    assert_eq!(f.due().await, [run]);

    assert!(f.runs.take(run, Utc::now()).await.unwrap().is_none());

    assert!(f.due().await.is_empty());
    let status = sqlx::query_scalar!(
        "SELECT status FROM scheduled_action_run WHERE run_id = $1 AND finished_at IS NOT NULL",
        run
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(status, "expired");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_that_lost_its_routine_neither_waits_nor_is_taken_up(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    f.wait(run, Utc::now() + Duration::hours(1)).await;
    let other = ClaimToken::generate().as_uuid();
    sqlx::query!(
        "UPDATE scheduled_action SET claim_token = $2 WHERE id = $1",
        f.routine,
        other
    )
    .execute(&f.pool)
    .await
    .unwrap();

    assert!(f.runs.take(run, Utc::now()).await.unwrap().is_none());
    let again = WaitingRun {
        run_id: run,
        action_id: f.routine,
        until: Utc::now(),
        so_far: RunSoFar::default(),
    };
    assert!(f.runs.wait(again).await.is_err());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_closed_accounts_waiting_run_does_not_go_on(pool: PgPool) {
    let f = fixture(pool).await;
    let run = f.start(Duration::minutes(1)).await;
    f.asked(run, "approved").await;
    f.wait(run, Utc::now() + Duration::hours(24)).await;
    let account = generate_uuid_v7();
    sqlx::query("INSERT INTO accounts (id, status) VALUES ($1, 'closed')")
        .bind(account)
        .execute(&f.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO account_user_links (account_id, user_profile_id, is_primary)
         VALUES ($1, $2, true)",
    )
    .bind(account)
    .bind(USER_A)
    .execute(&f.pool)
    .await
    .unwrap();

    assert!(f.runs.take(run, Utc::now()).await.unwrap().is_none());
    assert!(f.due().await.is_empty(), "it would come up in every pass");
}
