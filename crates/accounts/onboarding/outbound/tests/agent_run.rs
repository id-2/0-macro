use onboarding_core::agent::{AdvanceStep, Capability, Client, RunError, RunState, Step};
use onboarding_outbound::pg_agent_run::{self, RepoError, RunSnapshot};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;

const OWNER: &str = "macro|setup-owner@example.com";
const OTHER_USER: &str = "macro|setup-other@example.com";

async fn register(pool: &PgPool, user: &str) {
    let email = user.strip_prefix("macro|").unwrap();
    let rox_user_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $3)",
    )
    .bind(rox_user_id)
    .bind(email)
    .bind(format!("stripe_{rox_user_id}"))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#)
        .bind(user)
        .bind(email)
        .bind(rox_user_id)
        .execute(pool)
        .await
        .unwrap();
}

async fn connect(pool: &PgPool) {
    sqlx::query("INSERT INTO byo_mcp_connection VALUES ($1, 'ChatGPT', clock_timestamp())")
        .bind(OWNER)
        .execute(pool)
        .await
        .unwrap();
}

async fn owner_run(pool: &PgPool) -> RunSnapshot {
    pg_agent_run::status(pool, OWNER)
        .await
        .unwrap()
        .run
        .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn browser_waits_for_signed_connection_then_the_agent_resumes_the_same_run(pool: PgPool) {
    register(&pool, OWNER).await;
    register(&pool, OTHER_USER).await;
    pg_agent_run::start(&pool, OWNER, false, Some(Client::ChatGpt), None)
        .await
        .unwrap();
    let waiting = owner_run(&pool).await;
    assert_eq!(waiting.run.next_step(false), Some(Step::Connect));
    assert_eq!(waiting.run.capability, Capability::Cloud);

    connect(&pool).await;
    let status = pg_agent_run::status(&pool, OWNER).await.unwrap();
    assert_eq!(status.connection.unwrap().client_name, "ChatGPT");
    let pending = status.run.unwrap();
    assert_eq!(pending.run.next_step(true), Some(Step::Prompt));
    assert_eq!(pending.run.updated_at, waiting.run.updated_at);
    assert!(
        pg_agent_run::status(&pool, OTHER_USER)
            .await
            .unwrap()
            .connection
            .is_none()
    );

    pg_agent_run::start(&pool, OWNER, false, None, None)
        .await
        .unwrap();
    assert_eq!(owner_run(&pool).await.run.state, RunState::Waiting);
    pg_agent_run::start(&pool, OWNER, true, None, None)
        .await
        .unwrap();
    let active = owner_run(&pool).await;
    assert_eq!(active.id, waiting.id);
    assert_eq!(active.run.next_step(true), Some(Step::Memory));
    assert_eq!(active.run.state, RunState::Active);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_the_owner_can_write_and_only_a_human_reopens_an_expired_run(pool: PgPool) {
    register(&pool, OWNER).await;
    register(&pool, OTHER_USER).await;
    connect(&pool).await;
    pg_agent_run::start(&pool, OWNER, true, None, None)
        .await
        .unwrap();
    let id = owner_run(&pool).await.id;
    assert!(matches!(
        pg_agent_run::advance(&pool, OTHER_USER, id, AdvanceStep::Memory).await,
        Err(RepoError::Run(RunError::NotFound))
    ));
    assert!(matches!(
        pg_agent_run::freeze_rollback(&pool, OTHER_USER, id).await,
        Err(RepoError::Run(RunError::NotFound))
    ));

    sqlx::query("UPDATE byo_onboarding_run SET updated_at = clock_timestamp() - interval '24 hours' WHERE id = $1")
        .bind(id).execute(&pool).await.unwrap();
    assert!(owner_run(&pool).await.expired);
    assert!(matches!(
        pg_agent_run::advance(&pool, OWNER, id, AdvanceStep::Memory).await,
        Err(RepoError::Run(RunError::Expired))
    ));
    assert!(matches!(
        pg_agent_run::start(&pool, OWNER, true, None, None).await,
        Err(RepoError::Run(RunError::Expired))
    ));
    assert_eq!(
        owner_run(&pool).await.run.next_step(true),
        Some(Step::Memory)
    );

    pg_agent_run::start(&pool, OWNER, false, None, None)
        .await
        .unwrap();
    pg_agent_run::advance(&pool, OWNER, id, AdvanceStep::Memory)
        .await
        .unwrap();
    let reopened = owner_run(&pool).await;
    assert_eq!(reopened.id, id);
    assert!(!reopened.expired);
    assert_eq!(reopened.run.next_step(true), Some(Step::History));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn frozen_rollback_survives_failure_and_preserves_oauth_detection(pool: PgPool) {
    register(&pool, OWNER).await;
    connect(&pool).await;
    pg_agent_run::start(&pool, OWNER, true, None, None)
        .await
        .unwrap();
    let id = owner_run(&pool).await.id;
    sqlx::query("INSERT INTO byo_onboarding_item VALUES ($1, 'overview', 'pending', '{\"phase\":\"reserved\"}'), ($1, 'memory', 'entry', '{}')")
        .bind(id).execute(&pool).await.unwrap();
    let counts = owner_run(&pool).await.item_counts;
    assert_eq!(counts.get("memory"), Some(&1));
    assert!(!counts.contains_key("overview"));
    for step in [
        AdvanceStep::Memory,
        AdvanceStep::History,
        AdvanceStep::Connections,
    ] {
        pg_agent_run::advance(&pool, OWNER, id, step).await.unwrap();
    }
    assert!(matches!(
        pg_agent_run::advance(&pool, OWNER, id, AdvanceStep::Workspace).await,
        Err(RepoError::Run(RunError::WorkspaceInProgress))
    ));

    assert!(
        pg_agent_run::freeze_rollback(&pool, OWNER, id)
            .await
            .unwrap()
    );
    let mut failed_attempt = pool.begin().await.unwrap();
    assert!(
        pg_agent_run::serialize_rollback(&mut failed_attempt, OWNER, id)
            .await
            .unwrap()
    );
    pg_agent_run::lock_frozen(&mut failed_attempt, OWNER, id)
        .await
        .unwrap();
    sqlx::query("DELETE FROM byo_onboarding_item WHERE run_id = $1 AND kind = 'memory'")
        .bind(id)
        .execute(&mut *failed_attempt)
        .await
        .unwrap();
    failed_attempt.rollback().await.unwrap();
    assert_eq!(owner_run(&pool).await.item_counts.get("memory"), Some(&1));
    assert!(matches!(
        pg_agent_run::advance(&pool, OWNER, id, AdvanceStep::Memory).await,
        Err(RepoError::Run(RunError::RollbackInProgress))
    ));

    assert!(
        pg_agent_run::freeze_rollback(&pool, OWNER, id)
            .await
            .unwrap()
    );
    let mut retry = pool.begin().await.unwrap();
    assert!(
        pg_agent_run::serialize_rollback(&mut retry, OWNER, id)
            .await
            .unwrap()
    );
    pg_agent_run::lock_frozen(&mut retry, OWNER, id)
        .await
        .unwrap();
    sqlx::query("DELETE FROM byo_onboarding_item WHERE run_id = $1 AND kind = 'overview'")
        .bind(id)
        .execute(&mut *retry)
        .await
        .unwrap();
    pg_agent_run::finish_rollback(&mut retry, id, 1)
        .await
        .unwrap();
    retry.commit().await.unwrap();

    assert!(
        !pg_agent_run::freeze_rollback(&pool, OWNER, id)
            .await
            .unwrap()
    );
    let finished = pg_agent_run::status(&pool, OWNER).await.unwrap();
    assert_eq!(finished.connection.unwrap().client_name, "ChatGPT");
    let rolled_back = finished.run.unwrap();
    assert_eq!(rolled_back.run.state, RunState::RolledBack);
    assert_eq!(rolled_back.preserved_count, 1);
    assert!(rolled_back.item_counts.is_empty());
}
