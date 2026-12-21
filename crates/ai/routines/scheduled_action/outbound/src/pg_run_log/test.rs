use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::pg_bot_routines::test::{bots_routine, insert_agent};
use crate::pg_scheduled_action_repo::test::{
    USER_A, insert_user, sample_action, test_repo, user_owner,
};
use scheduled_action_core::ports::ScheduledActionRepo;

struct Fixture {
    log: PgRunLog,
    pool: PgPool,
    /// A daily routine of a personal bot.
    routine: Uuid,
}

async fn fixture(pool: PgPool) -> Fixture {
    insert_user(&pool, USER_A).await;
    let bot = insert_agent(&pool, USER_A, "mail", "in-memory").await;
    let routine = bots_routine(&pool, USER_A, bot, &[]).await.id.unwrap();
    Fixture {
        log: PgRunLog::new(pool.clone()),
        pool,
        routine,
    }
}

impl Fixture {
    async fn begin(&self, key: RunKey) -> (Uuid, BeginRun) {
        let run_id = generate_uuid_v7();
        let run = NewRun {
            action_id: self.routine,
            key,
            run_id,
            started_at: Utc::now(),
        };
        (run_id, self.log.begin(run).await.unwrap())
    }

    /// Run once by hand, ending as `status`. Whether that stopped the routine.
    async fn run(&self, status: RunStatus) -> bool {
        let (run_id, begun) = self.begin(RunKey::Manual(generate_uuid_v7())).await;
        assert_eq!(begun, BeginRun::Started);
        self.log.finish(run_id, status, Utc::now()).await.unwrap()
    }

    async fn reasons(&self) -> Vec<BlockReason> {
        test_repo(self.pool.clone())
            .get_action(&self.routine)
            .await
            .unwrap()
            .unwrap()
            .bot
            .unwrap()
            .block_reasons
    }

    async fn statuses(&self) -> Vec<(String, String)> {
        sqlx::query!(
            r#"SELECT run_key, status FROM scheduled_action_run
               WHERE action_id = $1 ORDER BY started_at"#,
            self.routine,
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
        .into_iter()
        .map(|run| (run.run_key, run.status))
        .collect()
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn one_firing_is_one_run(pool: PgPool) {
    let f = fixture(pool).await;
    let key = RunKey::Planned(Utc::now());

    let (first, begun) = f.begin(key).await;
    assert_eq!(begun, BeginRun::Started);
    f.log
        .finish(first, RunStatus::Completed, Utc::now())
        .await
        .unwrap();

    assert_eq!(f.begin(key).await.1, BeginRun::AlreadyRan);
    assert_eq!(f.statuses().await.len(), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_repeat_learns_what_the_attempt_that_died_did(pool: PgPool) {
    let f = fixture(pool).await;
    let key = RunKey::Planned(Utc::now());

    // Died before it acted: safe to run again.
    let (idle, _) = f.begin(key).await;
    let (acting, begun) = f.begin(key).await;
    assert_eq!(begun, BeginRun::Started);
    assert!(matches!(
        f.log.record_external_action(idle, "send_email", "x").await,
        Err(RecordActionError::NotRunning)
    ));

    f.log
        .record_external_action(acting, "send_email", "Sent the report\0 to Ada")
        .await
        .unwrap();
    let (repeat, begun) = f.begin(key).await;
    let sent = ExternalAction {
        kind: "send_email".into(),
        summary: "Sent the report to Ada".into(),
    };
    assert_eq!(begun, BeginRun::ActedBefore(vec![sent]));
    f.log
        .finish(repeat, RunStatus::Failed, Utc::now())
        .await
        .unwrap();
    assert!(matches!(
        f.log
            .record_external_action(repeat, "send_email", "x")
            .await,
        Err(RecordActionError::NotRunning)
    ));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_left_open_is_closed_by_the_next(pool: PgPool) {
    let f = fixture(pool).await;
    let (died, _) = f
        .begin(RunKey::Planned(Utc::now() - Duration::days(1)))
        .await;
    f.log.set_waiting(died, true).await.unwrap();
    assert_eq!(f.statuses().await[0].1, "waiting_for_owner");

    f.begin(RunKey::Planned(Utc::now())).await;

    let statuses: Vec<_> = f.statuses().await.into_iter().map(|run| run.1).collect();
    assert_eq!(statuses, ["cancelled", "running"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn three_failures_in_a_row_stop_a_bots_routine(pool: PgPool) {
    let f = fixture(pool).await;

    assert!(!f.run(RunStatus::Failed).await);
    assert!(!f.run(RunStatus::Failed).await);
    // A success starts the count again; other ends leave it alone.
    f.run(RunStatus::Completed).await;
    assert!(!f.run(RunStatus::Failed).await);
    for other in [
        RunStatus::Expired,
        RunStatus::LimitReached,
        RunStatus::Cancelled,
    ] {
        assert!(!f.run(other).await);
    }
    assert!(!f.run(RunStatus::Failed).await);
    assert!(f.reasons().await.is_empty());

    assert!(f.run(RunStatus::Failed).await);
    assert_eq!(f.reasons().await, [BlockReason::Failures]);
    let repo = test_repo(f.pool.clone());
    assert!(
        repo.get_next_unclaimed_actions(10)
            .await
            .unwrap()
            .is_empty()
    );
    // Already stopped, so its owner isn't told again.
    assert!(!f.run(RunStatus::Failed).await);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn closing_a_run_again_counts_its_failure_once(pool: PgPool) {
    let f = fixture(pool).await;
    let (run, _) = f.begin(RunKey::Manual(generate_uuid_v7())).await;

    for _ in 0..3 {
        let stopped = f.log.finish(run, RunStatus::Failed, Utc::now()).await;
        assert!(!stopped.unwrap());
    }

    assert!(f.reasons().await.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_routine_without_a_bot_is_never_stopped_by_failures(pool: PgPool) {
    let mut f = fixture(pool).await;
    let unbound = test_repo(f.pool.clone())
        .create_action(sample_action(user_owner(USER_A), "unbound"), None)
        .await
        .unwrap();
    f.routine = unbound.id.unwrap();

    for _ in 0..4 {
        assert!(!f.run(RunStatus::Failed).await);
    }

    let repo = test_repo(f.pool.clone());
    let polled = repo.get_next_unclaimed_actions(10).await.unwrap();
    assert!(polled.iter().any(|action| action.id == unbound.id));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_time_that_comes_while_a_run_waits_is_skipped(pool: PgPool) {
    let f = fixture(pool).await;
    let (run, _) = f.begin(RunKey::Manual(generate_uuid_v7())).await;
    f.log.set_waiting(run, true).await.unwrap();
    // Two daily firings behind: the stored one and the one a day later.
    let missed = Utc::now() - Duration::hours(30);
    sqlx::query!(
        "UPDATE scheduled_action SET next_run_at = $2 WHERE id = $1",
        f.routine,
        missed,
    )
    .execute(&f.pool)
    .await
    .unwrap();

    f.log
        .finish(run, RunStatus::Completed, Utc::now())
        .await
        .unwrap();

    let skipped: Vec<_> = f
        .statuses()
        .await
        .into_iter()
        .filter(|(key, status)| key.starts_with("at:") && status == "skipped")
        .collect();
    assert!((2..=3).contains(&skipped.len()), "{skipped:?}");
    let next = test_repo(f.pool.clone())
        .get_action(&f.routine)
        .await
        .unwrap()
        .unwrap()
        .next_run_at;
    assert!(next.unwrap() > Utc::now());
}
