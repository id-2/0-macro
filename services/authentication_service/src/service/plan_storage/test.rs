use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::raise_to_plan;

async fn quota(pool: &PgPool, account: Uuid) -> i64 {
    sqlx::query_scalar("SELECT quota_bytes FROM storage_accounts WHERE owner_id = $1")
        .bind(account)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn set_storage(pool: &PgPool, tier: &str, bytes: i64) {
    sqlx::query("UPDATE owner_plan_terms SET storage_quota_bytes = $2 WHERE tier = $1")
        .bind(tier)
        .bind(bytes)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn storage_follows_the_plan_up_and_never_down(pool: PgPool) {
    let account = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO accounts (id, status, plan_tier, activated_at)
         VALUES ($1, 'active', 'rox_pilot', now())",
    )
    .bind(account)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes)
         VALUES ('account', $1, 1000000000000)",
    )
    .bind(account)
    .execute(&pool)
    .await
    .unwrap();

    set_storage(&pool, "business", 5_000_000_000_000).await;
    assert!(!raise_to_plan(&pool, account).await.unwrap());
    assert_eq!(quota(&pool, account).await, 1_000_000_000_000);

    set_storage(&pool, "free", 2_000_000_000_000).await;
    assert!(raise_to_plan(&pool, account).await.unwrap());
    set_storage(&pool, "free", 1_000_000_000_000).await;
    assert!(!raise_to_plan(&pool, account).await.unwrap());
    assert_eq!(quota(&pool, account).await, 2_000_000_000_000);
}
