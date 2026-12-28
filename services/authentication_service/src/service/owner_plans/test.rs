use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use user_quota::storage_quota::{
    PgStorageQuotaStore, PhysicalPoolState, StorageOwner, raise_personal_quota_to_plan,
};
use uuid::Uuid;

use super::{prepare, read};
use crate::service::owner_change::ChangeError;

/// Prepares twice, as the preview and the signed command do, and applies.
async fn change(conn: &mut PgConnection, input: Value) -> Result<Value, ChangeError> {
    let (preview, _) = prepare(conn, &input).await?;
    let (signed, action) = prepare(conn, &input).await?;
    assert_eq!(json!(preview), json!(signed), "the preview must hold");
    action.apply(conn, Uuid::now_v7()).await
}

fn save(tier: &str, revision: i32, fields: Value) -> Value {
    let mut command = json!({"action": "save_terms", "tier": tier,
                             "expected_revision": revision, "sale_closed": false});
    for (field, value) in fields.as_object().expect("fields") {
        command[field] = value.clone();
    }
    command
}

async fn plan(conn: &mut PgConnection, index: usize) -> Value {
    read(conn, json!({})).await.expect("read")["plans"][index].clone()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_owner_changes_a_plan_and_returns_it_to_built_in(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let untouched = plan(conn, 2).await;
    assert_eq!(untouched["tier"], "business");
    assert_eq!(untouched["sale"], "open");
    assert_eq!(untouched["changed_at"], Value::Null);
    assert_eq!(untouched["built_in"]["max_active_routines"], 3_000);

    let edit = save(
        "business",
        1,
        json!({"description": " For teams ", "benefits": ["Support", " "], "monthly_price_cents": 12_000}),
    );
    change(conn, edit.clone()).await.expect("save");
    let changed = plan(conn, 2).await;
    assert_eq!(changed["terms"]["description"], "For teams");
    assert_eq!(changed["terms"]["benefits"], json!(["Support"]));
    assert_eq!(changed["terms"]["revision"], 2);
    assert_eq!(changed["sale"], "price_not_charged_yet");

    // The screen that still shows revision 1 cannot overwrite revision 2.
    assert!(matches!(
        change(conn, edit).await,
        Err(ChangeError::Conflict)
    ));

    change(conn, save("business", 2, json!({})))
        .await
        .expect("reset");
    assert_eq!(plan(conn, 2).await["sale"], "open");
    // Saving the same thing again is not a change to sign.
    assert!(matches!(
        change(conn, save("business", 3, json!({}))).await,
        Err(ChangeError::Invalid)
    ));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn impossible_terms_are_refused(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    for (tier, fields) in [
        ("free", json!({"sale_closed": true})),
        ("free", json!({"monthly_price_cents": 100})),
        ("max", json!({"monthly_price_cents": 0})),
        ("max", json!({"max_active_routines": 0})),
        // Less than everyone already has.
        ("max", json!({"storage_quota_bytes": 999_999_999_999_i64})),
        ("max", json!({"description": "x".repeat(301)})),
        ("max", json!({"benefits": vec!["x"; 13]})),
        ("max", json!({"included_ai_cents_per_seat": 5})),
        ("gold", json!({"sale_closed": true})),
    ] {
        assert!(
            matches!(
                change(conn, save(tier, 1, fields.clone())).await,
                Err(ChangeError::Invalid)
            ),
            "{tier} {fields}"
        );
    }
}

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
    assert!(!raise_personal_quota_to_plan(&pool, account).await.unwrap());
    assert_eq!(quota(&pool, account).await, 1_000_000_000_000);

    set_storage(&pool, "free", 2_000_000_000_000).await;
    assert!(raise_personal_quota_to_plan(&pool, account).await.unwrap());
    set_storage(&pool, "free", 1_000_000_000_000).await;
    assert!(!raise_personal_quota_to_plan(&pool, account).await.unwrap());
    assert_eq!(quota(&pool, account).await, 2_000_000_000_000);

    // An upload counts the plan's storage before the storage page is opened.
    set_storage(&pool, "free", 4_000_000_000_000).await;
    let store = PgStorageQuotaStore::new(pool.clone());
    store
        .upsert_physical_pool(&PhysicalPoolState::new_healthy(
            "primary",
            9_000_000_000_000,
            0,
            0,
            chrono::Utc::now(),
        ))
        .await
        .unwrap();
    store
        .reserve_upload(
            StorageOwner::account(account),
            Uuid::now_v7(),
            3_000_000_000_000,
            0,
            chrono::Duration::minutes(5),
        )
        .await
        .unwrap();
    assert_eq!(quota(&pool, account).await, 4_000_000_000_000);
}
