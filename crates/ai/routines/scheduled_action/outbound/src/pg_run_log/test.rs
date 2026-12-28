use chrono::Duration;
use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::pg_bot_routines::test::{bots_routine, insert_agent};
use crate::pg_scheduled_action_repo::test::{
    USER_A, give_account, insert_user, sample_action, set_account_status, test_repo, user_owner,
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
            dry_run: None,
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

/// Even one whose run was cut short: a scheduled firing would start over.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn one_confirmed_plan_is_one_run(pool: PgPool) {
    let f = fixture(pool).await;
    let key = RunKey::Confirmed(generate_uuid_v7());

    let (cut_short, begun) = f.begin(key).await;
    assert_eq!(begun, BeginRun::Started);
    assert_eq!(f.begin(key).await.1, BeginRun::AlreadyRan);
    assert_eq!(f.statuses().await, [(key.to_string(), "running".into())]);
    f.log
        .finish(cut_short, RunStatus::Completed, Utc::now())
        .await
        .unwrap();
    assert_eq!(f.begin(key).await.1, BeginRun::AlreadyRan);

    let another = RunKey::Confirmed(generate_uuid_v7());
    assert_eq!(f.begin(another).await.1, BeginRun::Started);
    assert_eq!(f.statuses().await.len(), 2);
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

/// Only the owner's own trial of what the routine does now lets it be
/// switched on, and no trial counts as a run that failed or succeeded.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_owners_finished_trial_of_the_routine_as_it_is_lifts_the_dry_run(pool: PgPool) {
    let f = fixture(pool).await;
    let repo = test_repo(f.pool.clone());
    let routine = repo.get_action(&f.routine).await.unwrap().unwrap();
    let current = DefinitionDigest::of(&routine.task, &routine.trigger).unwrap();
    let other = serde_json::json!({ "user_prompt": "something else" });
    let changed = DefinitionDigest::of(&other, &routine.trigger).unwrap();
    let bots = crate::pg_bot_routines::PgBotRoutines::new(f.pool.clone());
    use scheduled_action_core::block_reasons::{BlockScope, BotRoutineRepo as _};
    use scheduled_action_core::dry_run::DryRun;
    for reason in [BlockReason::AwaitingDryRun, BlockReason::MissingConnection] {
        bots.add_reason(&BlockScope::Routine(f.routine), reason)
            .await
            .unwrap();
    }
    let trial = async |by_person, definition, status| {
        let run_id = generate_uuid_v7();
        f.log
            .begin(NewRun {
                action_id: f.routine,
                key: RunKey::Manual(run_id),
                run_id,
                started_at: Utc::now(),
                dry_run: Some(DryRun {
                    by_person,
                    definition,
                }),
            })
            .await
            .unwrap();
        assert!(f.log.is_dry_run(run_id).await.unwrap());
        assert!(!f.log.finish(run_id, status, Utc::now()).await.unwrap());
        run_id
    };

    for _ in 0..3 {
        trial(true, current, RunStatus::Failed).await;
    }
    trial(false, current, RunStatus::Completed).await;
    trial(true, changed, RunStatus::Completed).await;
    let waits = [BlockReason::AwaitingDryRun, BlockReason::MissingConnection];
    assert_eq!(f.reasons().await, waits);
    assert_eq!(f.log.tried_out(f.routine, current).await.unwrap(), None);

    let tried = trial(true, current, RunStatus::Completed).await;
    assert_eq!(f.reasons().await, [BlockReason::MissingConnection]);
    assert_eq!(
        f.log.tried_out(f.routine, current).await.unwrap(),
        Some(tried)
    );
    let latest = f.log.latest(f.routine).await.unwrap().unwrap();
    assert_eq!(
        (latest.run_id, latest.status),
        (tried, RunStatus::Completed)
    );
    assert_eq!(latest.definition, current.to_string());
}

/// A routine waiting to be tried out is claimed for a trial and nothing else;
/// any other reason holds for a trial too.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_trial_claims_a_routine_that_only_waits_to_be_tried_out(pool: PgPool) {
    let f = fixture(pool).await;
    let bots = crate::pg_bot_routines::PgBotRoutines::new(f.pool.clone());
    use scheduled_action_core::block_reasons::{BlockScope, BotRoutineRepo as _};
    let scope = BlockScope::Routine(f.routine);
    let repo = test_repo(f.pool.clone());
    bots.add_reason(&scope, BlockReason::AwaitingDryRun)
        .await
        .unwrap();
    let routine = repo.get_action(&f.routine).await.unwrap().unwrap();
    let revision = routine.configuration_revision;

    let run = repo.claim_action(&f.routine, revision, routine.next_run_at);
    assert!(run.await.is_err());
    let token = repo.claim_dry_run(&f.routine, revision).await.unwrap();
    // One slot, whoever runs.
    assert!(repo.claim_dry_run(&f.routine, revision).await.is_err());
    repo.release_action(&f.routine, token).await.unwrap();

    bots.add_reason(&scope, BlockReason::DailyLimit)
        .await
        .unwrap();
    assert!(repo.claim_dry_run(&f.routine, revision).await.is_err());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_closed_accounts_routine_is_not_tried_out(pool: PgPool) {
    let f = fixture(pool).await;
    let account = give_account(&f.pool, USER_A, "active").await;
    let repo = test_repo(f.pool.clone());
    let routine = repo.get_action(&f.routine).await.unwrap().unwrap();
    let revision = routine.configuration_revision;

    set_account_status(&f.pool, account, "closed").await;
    assert!(repo.claim_dry_run(&f.routine, revision).await.is_err());

    set_account_status(&f.pool, account, "active").await;
    repo.claim_dry_run(&f.routine, revision).await.unwrap();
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

/// It waits for other runs of its owner's to end: what it runs on stays due,
/// but it lets other routines go first meanwhile.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_put_off_leaves_its_firing_due_a_little_later(pool: PgPool) {
    let f = fixture(pool).await;
    let repo = test_repo(f.pool.clone());
    let due = Utc::now() - Duration::minutes(1);
    sqlx::query!(
        "UPDATE scheduled_action SET next_run_at = $2 WHERE id = $1",
        f.routine,
        due
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let stored = repo.get_action(&f.routine).await.unwrap().unwrap();
    let token = repo
        .claim_action(
            &f.routine,
            stored.configuration_revision,
            stored.next_run_at,
        )
        .await
        .unwrap();
    let run = NewRun {
        action_id: f.routine,
        key: RunKey::Planned(due),
        run_id: token.as_uuid(),
        started_at: Utc::now(),
        dry_run: None,
    };
    f.log.begin(run).await.unwrap();
    let polled = async || {
        let due = repo.get_next_unclaimed_actions(10).await.unwrap();
        due.iter().any(|action| action.id == Some(f.routine))
    };

    let later = Utc::now() + Duration::minutes(2);
    f.log.postpone(run.run_id, later).await.unwrap();

    assert!(f.statuses().await.is_empty());
    assert!(!polled().await);
    assert!(f.log.postpone(run.run_id, later).await.is_err());
    sqlx::query!("UPDATE scheduled_action SET postponed_until = now()")
        .execute(&f.pool)
        .await
        .unwrap();
    assert!(polled().await, "the same firing is still due");
    assert_eq!(f.begin(RunKey::Planned(due)).await.1, BeginRun::Started);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn competing_previews_claim_once_and_never_authorize_the_routine(pool: PgPool) {
    use scheduled_action_core::dry_run::{TrialAdmission, TrialRequest};
    use scheduled_action_core::models::{ActionPolicyError, AlreadyRunningError};

    let f = fixture(pool).await;
    let repo = test_repo(f.pool.clone());
    let action = repo.get_action(&f.routine).await.unwrap().unwrap();
    let definition = DefinitionDigest::of(&action.task, &action.trigger).unwrap();
    let request = TrialRequest {
        expected_revision: action.configuration_revision,
        idempotency_key: generate_uuid_v7(),
    };
    assert!(repo.find_trial(f.routine, None).await.unwrap().is_none());
    let (a, b) = tokio::join!(
        repo.admit_trial(f.routine, request, definition, Utc::now()),
        repo.admit_trial(f.routine, request, definition, Utc::now()),
    );
    let (token, replay) = match (a.unwrap(), b.unwrap()) {
        (TrialAdmission::Started(token), TrialAdmission::Replay(id))
        | (TrialAdmission::Replay(id), TrialAdmission::Started(token)) => (token, id),
        _ => panic!("one start and one replay expected"),
    };
    assert_eq!(replay, token.as_uuid());
    assert_eq!(
        repo.replay_trial(f.routine, request).await.unwrap(),
        Some(replay)
    );
    assert!(
        repo.replay_trial(generate_uuid_v7(), request)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(f.statuses().await.len(), 1);
    let view = repo.find_trial(f.routine, None).await.unwrap().unwrap();
    assert_eq!(view.receipt.run_id, replay);
    assert_eq!(view.receipt.revision, request.expected_revision.get());
    assert_eq!(view.status, RunStatus::Running);
    assert!(!f.log.latest(f.routine).await.unwrap().unwrap().by_person);
    assert!(
        repo.find_trial(generate_uuid_v7(), Some(replay))
            .await
            .unwrap()
            .is_none()
    );

    let other = TrialRequest {
        idempotency_key: generate_uuid_v7(),
        ..request
    };
    assert!(
        repo.admit_trial(f.routine, other, definition, Utc::now())
            .await
            .unwrap_err()
            .is::<AlreadyRunningError>()
    );
    f.log
        .finish(replay, RunStatus::Completed, Utc::now())
        .await
        .unwrap();
    repo.release_action(&f.routine, token).await.unwrap();
    assert_eq!(f.log.tried_out(f.routine, definition).await.unwrap(), None);
    assert_eq!(
        repo.admit_trial(f.routine, request, definition, Utc::now())
            .await
            .unwrap(),
        TrialAdmission::Replay(replay)
    );

    // An edit between loading the action and claiming it fences both a
    // fresh request on the old revision and key reuse for the new revision.
    sqlx::query!(
        "UPDATE scheduled_action SET configuration_revision = configuration_revision + 1 WHERE id = $1",
        f.routine
    )
    .execute(&f.pool)
    .await
    .unwrap();
    let changed = TrialRequest {
        expected_revision: request.expected_revision.next().unwrap(),
        ..request
    };
    for invalid in [other, changed] {
        let error = repo
            .admit_trial(f.routine, invalid, definition, Utc::now())
            .await
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<ActionPolicyError>(),
            Some(ActionPolicyError::UpdateConflict)
        ));
    }
    assert_eq!(f.statuses().await.len(), 1);
    let view = repo
        .find_trial(f.routine, Some(replay))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(view.status, RunStatus::Completed);
}
