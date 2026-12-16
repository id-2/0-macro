//! Owner service-controls smoke (PR8/U10, AE15).
//!
//! Returns early when neither `LOCAL_E2E_DATABASE_URL` nor `DATABASE_URL` is
//! set, and again when the quota tables are absent. Otherwise it drives the
//! real quota ledger: a lowered team contribution enters deficit mode (new
//! team growth rejected locally, existing bytes untouched, personal writes
//! unaffected) and restoring the contribution recovers.

use chrono::Duration;

use anyhow::Context;
use sqlx::{PgPool, Row};
use user_quota::storage_quota::{
    PgStorageQuotaStore, StorageOwner, StorageQuotaError, TEAM_BASE_QUOTA_BYTES,
};
use uuid::Uuid;

fn database_url() -> Option<String> {
    std::env::var("LOCAL_E2E_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .ok()
        .filter(|url| !url.trim().is_empty())
}

async fn table_present(pool: &PgPool, table: &str) -> anyhow::Result<bool> {
    let present: bool = sqlx::query("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(pool)
        .await
        .context("probing table")?
        .try_get(0)
        .context("reading probe")?;
    Ok(present)
}

#[tokio::test]
async fn owner_service_controls_ae15() -> anyhow::Result<()> {
    let Some(url) = database_url() else {
        eprintln!("skipping owner_service_controls: set LOCAL_E2E_DATABASE_URL or DATABASE_URL");
        return Ok(());
    };
    let pool = PgPool::connect(&url)
        .await
        .context("connecting to e2e database")?;
    for table in [
        "accounts",
        "storage_accounts",
        "team_storage_contributions",
        "storage_reservations",
        "physical_pool_state",
    ] {
        if !table_present(&pool, table).await? {
            eprintln!("skipping owner_service_controls: table {table} is absent");
            return Ok(());
        }
    }

    let team_id = Uuid::now_v7();
    let member_id = Uuid::now_v7();
    let store = PgStorageQuotaStore::new(pool.clone());
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(member_id)
        .execute(&pool)
        .await
        .context("seeding account")?;
    store
        .ensure_account(member_id)
        .await
        .context("seeding personal quota")?;
    store
        .ensure_team(team_id)
        .await
        .context("seeding team quota")?;
    sqlx::query(
        "INSERT INTO physical_pool_state
         (pool_id, limit_bytes, usage_bytes, safety_margin_bytes, reserved_bytes, observed_at)
         VALUES ('primary', 100000000000000, 0, 0, 0, now())
         ON CONFLICT (pool_id) DO NOTHING",
    )
    .execute(&pool)
    .await
    .context("seeding pool telemetry")?;

    store
        .set_contribution(member_id, team_id, 1_000_000_000_000)
        .await
        .context("funding team")?;
    let used = TEAM_BASE_QUOTA_BYTES + 50_000;
    let upload = Uuid::now_v7();
    store
        .reserve_upload(
            StorageOwner::team(team_id),
            upload,
            used,
            0,
            Duration::seconds(60),
        )
        .await
        .context("reserving team usage")?;
    store
        .commit_upload(upload, used)
        .await
        .context("committing team usage")?;

    // Lower below the covered usage: deficit, writes blocked, bytes kept.
    let outcome = store
        .set_contribution(member_id, team_id, 1_000)
        .await
        .context("lowering contribution")?;
    assert!(outcome.consented_cap_bytes == 1_000);
    let summary = store
        .team_summary(team_id)
        .await
        .context("reading deficit")?;
    assert!(
        summary.deficit_bytes > 0,
        "expected deficit, got {summary:?}"
    );
    assert_eq!(summary.used_bytes, used, "deficit must not delete bytes");
    let rejected = store
        .reserve_upload(
            StorageOwner::team(team_id),
            Uuid::now_v7(),
            1,
            0,
            Duration::seconds(60),
        )
        .await
        .expect_err("team growth must be rejected in deficit");
    assert!(
        matches!(rejected, StorageQuotaError::TeamInDeficit { .. }),
        "unexpected rejection: {rejected}"
    );
    let personal = Uuid::now_v7();
    store
        .reserve_upload(
            StorageOwner::account(member_id),
            personal,
            1,
            0,
            Duration::seconds(60),
        )
        .await
        .context("personal writes stay unaffected")?;
    store.release_upload(personal).await?;

    // Restore: deficit clears, team growth resumes.
    store
        .set_contribution(member_id, team_id, 1_000_000_000_000)
        .await
        .context("restoring contribution")?;
    let recovered = store.team_summary(team_id).await?;
    assert_eq!(recovered.deficit_bytes, 0);
    let resumed = Uuid::now_v7();
    store
        .reserve_upload(
            StorageOwner::team(team_id),
            resumed,
            1,
            0,
            Duration::seconds(60),
        )
        .await
        .context("team writes resume after recovery")?;
    store.release_upload(resumed).await?;

    sqlx::query("DELETE FROM storage_reservations WHERE owner_id = $1 OR owner_id = $2")
        .bind(team_id)
        .bind(member_id)
        .execute(&pool)
        .await?;
    sqlx::query("DELETE FROM team_storage_contributions WHERE team_id = $1")
        .bind(team_id)
        .execute(&pool)
        .await?;
    sqlx::query("DELETE FROM storage_accounts WHERE owner_id = $1 OR owner_id = $2")
        .bind(team_id)
        .bind(member_id)
        .execute(&pool)
        .await?;
    sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(member_id)
        .execute(&pool)
        .await?;
    Ok(())
}
