//! Live-database regressions for approval requests, answers and the outbox.
use super::*;
use chrono::TimeDelta;
use rox_db_migrator::ROX_DB_MIGRATIONS;

const CHANNEL: Uuid = Uuid::from_u128(0xc4a);

async fn team(pool: &PgPool) -> Uuid {
    let account = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO rox_user(id,username,email,stripe_customer_id) VALUES($1,'owner@example.test','owner@example.test',$2)",
        account,
        format!("fixture-{account}")
    )
    .execute(pool)
    .await
    .expect("account");
    sqlx::query!(
        r#"INSERT INTO "User"(id,email,rox_user_id) VALUES('macro|owner@example.test','owner@example.test',$1)"#,
        account
    )
    .execute(pool)
    .await
    .expect("user");
    let team = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team(id,name,owner_id) VALUES($1,'Fixture','macro|owner@example.test')",
        team
    )
    .execute(pool)
    .await
    .expect("team");
    team
}

fn agent() -> RoxUserIdStr<'static> {
    user("macro|agent@example.test".into()).expect("fixture")
}

fn owner() -> RoxUserIdStr<'static> {
    user("macro|owner@example.test".into()).expect("fixture")
}

fn ask(team: Uuid, expires_at: DateTime<Utc>) -> NewApprovalRequest {
    NewApprovalRequest {
        id: Uuid::now_v7(),
        team,
        agent: agent(),
        channel: CHANNEL,
        danger: AgentApprovalDanger::Payment,
        purpose: "Pay the invoice?".into(),
        screenshot: Some(AgentApprovalScreenshot {
            file_id: "file-1".into(),
            width: 1280,
            height: 800,
        }),
        addressed_to: vec![owner()],
        expires_at,
    }
}

async fn event_kinds(pool: &PgPool, request: Uuid) -> Vec<String> {
    sqlx::query_scalar!(
        "SELECT kind FROM agent_approval_request_events WHERE request_id=$1 ORDER BY id",
        request
    )
    .fetch_all(pool)
    .await
    .expect("events")
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn one_open_request_per_ask_and_lazy_expiry(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;

    let ApprovalOpened::Created(first) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    assert_eq!(first.status, ApprovalStatus::Open);
    assert_eq!(
        first.screenshot,
        Some(AgentApprovalScreenshot {
            file_id: "file-1".into(),
            width: 1280,
            height: 800,
        })
    );
    assert_eq!(event_kinds(&pool, first.id).await, vec!["created"]);

    let ApprovalOpened::Existing(again) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected the open request");
    };
    assert_eq!(again.id, first.id);
    assert_eq!(event_kinds(&pool, first.id).await, vec!["created"]);

    // Lapse the open request: the next ask expires it and opens a new one.
    sqlx::query!(
        "UPDATE agent_approval_requests SET expires_at=now()-interval '1 second' WHERE id=$1",
        first.id
    )
    .execute(&pool)
    .await
    .expect("lapse");
    let ApprovalOpened::Created(second) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request after expiry");
    };
    assert_ne!(second.id, first.id);
    let lapsed = repository
        .request(first.id)
        .await
        .expect("read")
        .expect("stored");
    assert_eq!(lapsed.status, ApprovalStatus::Expired);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_answer_commits_once_with_its_event_and_an_approval_is_spent_once(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };

    // Not approved: nothing to spend.
    assert!(
        repository
            .mark_used(request.id, AgentApprovalDanger::Payment)
            .await
            .expect("use")
            .is_none()
    );

    let approved = repository
        .answer(request.id, Answer::Approve, &owner())
        .await
        .expect("answer")
        .expect("open request");
    assert_eq!(approved.status, ApprovalStatus::Approved);
    assert_eq!(approved.answered_by, Some(owner()));
    assert!(approved.answered_at.is_some());
    assert!(
        repository
            .answer(request.id, Answer::Decline, &owner())
            .await
            .expect("answer")
            .is_none()
    );
    assert_eq!(
        event_kinds(&pool, request.id).await,
        vec!["created", "answered"]
    );

    // Another danger never spends it.
    assert!(
        repository
            .mark_used(request.id, AgentApprovalDanger::SendMoney)
            .await
            .expect("use")
            .is_none()
    );
    let used = repository
        .mark_used(request.id, AgentApprovalDanger::Payment)
        .await
        .expect("use")
        .expect("approved");
    assert!(used.used_at.is_some());
    assert!(
        repository
            .mark_used(request.id, AgentApprovalDanger::Payment)
            .await
            .expect("use")
            .is_none()
    );
}

// Force an operation to wait for this row, then expire it before releasing
// the lock. Observing the waiting backend avoids sleep-based race setup.
async fn expire_during_lock_wait(
    pool: &PgPool,
    id: Uuid,
    operation: impl std::future::Future<Output = Result<Option<StoredApprovalRequest>, ApprovalError>>,
) {
    let mut locker = pool.begin().await.expect("begin locker");
    sqlx::query!(
        "SELECT id FROM agent_approval_requests WHERE id=$1 FOR UPDATE",
        id
    )
    .fetch_one(&mut *locker)
    .await
    .expect("lock request");
    let blocker = sqlx::query_scalar!(r#"SELECT pg_backend_pid() AS "pid!""#)
        .fetch_one(&mut *locker)
        .await
        .expect("locker pid");
    let release = async {
        let started = std::time::Instant::now();
        loop {
            let waiting = sqlx::query_scalar!(
                r#"SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid))) AS "waiting!""#,
                blocker
            )
            .fetch_one(pool)
            .await
            .expect("observe wait");
            if waiting {
                break;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(1),
                "operation did not reach the row lock"
            );
            tokio::task::yield_now().await;
        }
        sqlx::query!(
            "UPDATE agent_approval_requests SET expires_at=clock_timestamp() WHERE id=$1",
            id
        )
        .execute(&mut *locker)
        .await
        .expect("expire request while locked");
        locker.commit().await.expect("release row lock");
    };
    let (result, ()) = tokio::join!(operation, release);
    assert!(result.expect("operation").is_none());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_request_expiring_while_waiting_for_its_lock_cannot_be_answered(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    let owner = owner();
    expire_during_lock_wait(
        &pool,
        request.id,
        repository.answer(request.id, Answer::Approve, &owner),
    )
    .await;
    let stored = repository
        .request(request.id)
        .await
        .expect("read")
        .expect("stored");
    assert_eq!(stored.answered_at, None);
    assert_eq!(event_kinds(&pool, request.id).await, vec!["created"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_approval_expiring_while_waiting_for_its_lock_cannot_be_spent(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    repository
        .answer(request.id, Answer::Approve, &owner())
        .await
        .expect("answer")
        .expect("approved");
    expire_during_lock_wait(
        &pool,
        request.id,
        repository.mark_used(request.id, AgentApprovalDanger::Payment),
    )
    .await;
    let stored = repository
        .request(request.id)
        .await
        .expect("read")
        .expect("stored");
    assert_eq!(stored.used_at, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_answers_commit_one_decision_and_one_outbox_event(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    let owner = owner();

    let (approved, declined) = tokio::join!(
        repository.answer(request.id, Answer::Approve, &owner),
        repository.answer(request.id, Answer::Decline, &owner),
    );
    let approved = approved.expect("approve request");
    let declined = declined.expect("decline request");
    assert_ne!(approved.is_some(), declined.is_some());
    if let Some(row) = &approved {
        assert_eq!(row.status, ApprovalStatus::Approved);
    }
    if let Some(row) = &declined {
        assert_eq!(row.status, ApprovalStatus::Declined);
    }

    let stored = repository
        .request(request.id)
        .await
        .expect("read")
        .expect("stored request");
    let winner = approved.or(declined).expect("one recorded decision");
    assert_eq!(stored.status, winner.status);
    assert_eq!(stored.answered_by, Some(owner));
    assert!(stored.answered_at.is_some());
    assert_eq!(stored.used_at, None);
    assert_eq!(
        event_kinds(&pool, request.id).await,
        vec!["created", "answered"]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn concurrent_spends_commit_only_one_use(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    repository
        .answer(request.id, Answer::Approve, &owner())
        .await
        .expect("answer")
        .expect("approved");

    let (first, second) = tokio::join!(
        repository.mark_used(request.id, AgentApprovalDanger::Payment),
        repository.mark_used(request.id, AgentApprovalDanger::Payment),
    );
    let first = first.expect("first spend");
    let second = second.expect("second spend");
    assert_ne!(first.is_some(), second.is_some());

    let winning_use = first.or(second).expect("one successful spend");
    assert!(winning_use.used_at.is_some());
    let stored = repository
        .request(request.id)
        .await
        .expect("read")
        .expect("stored request");
    assert_eq!(stored.used_at, winning_use.used_at);
    assert!(
        repository
            .mark_used(request.id, AgentApprovalDanger::Payment)
            .await
            .expect("retry")
            .is_none()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn expired_approval_cannot_be_spent(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    repository
        .answer(request.id, Answer::Approve, &owner())
        .await
        .expect("answer")
        .expect("approved");
    sqlx::query!(
        "UPDATE agent_approval_requests SET expires_at=now()-interval '1 second' WHERE id=$1",
        request.id
    )
    .execute(&pool)
    .await
    .expect("lapse");

    assert!(
        repository
            .mark_used(request.id, AgentApprovalDanger::Payment)
            .await
            .expect("expired spend")
            .is_none()
    );
    let stored = repository
        .request(request.id)
        .await
        .expect("read")
        .expect("stored request");
    assert_eq!(stored.used_at, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_expired_request_cannot_be_answered(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() - TimeDelta::seconds(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    assert!(
        repository
            .answer(request.id, Answer::Approve, &owner())
            .await
            .expect("answer")
            .is_none()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn delivered_events_leave_the_queue_and_failed_ones_back_off(pool: PgPool) {
    let repository = PgApprovalRepository::new(pool.clone());
    let team = team(&pool).await;
    let ApprovalOpened::Created(request) = repository
        .open(ask(team, Utc::now() + TimeDelta::hours(1)))
        .await
        .expect("open")
    else {
        panic!("expected a new request");
    };
    repository
        .answer(request.id, Answer::Decline, &owner())
        .await
        .expect("answer")
        .expect("open request");

    let due = repository.undelivered_events().await.expect("due");
    assert_eq!(due.len(), 2);
    assert_eq!(due[0].kind, ApprovalEventKind::Created);
    assert_eq!(due[1].kind, ApprovalEventKind::Answered);
    assert_eq!(due[1].request.status, ApprovalStatus::Declined);

    repository.event_delivered(due[0].id).await.expect("mark");
    repository.defer_event(due[1].id).await.expect("defer");
    assert!(
        repository
            .undelivered_events()
            .await
            .expect("due")
            .is_empty()
    );
}
