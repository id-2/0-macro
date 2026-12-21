//! Rolling 24h / 30d USD ceilings: validation, audited preview/apply, and the
//! exact keys Core reads from the supply config snapshot.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{ChangeError, prepare};

const SOURCE: &str = "0190f7a4-0000-7000-8000-00000000a705";

fn usd_source() -> Value {
    json!({
        "action": "upsert_source",
        "source_id": SOURCE,
        "pool_id": "pool_paid_api",
        "provider": "openai_api",
        "route_provider": "openai-window-caps",
        "max_request_micro_usd": 25_000,
        "source_kind": "api_key",
        "display_name": "Window caps",
        "models": ["gpt-4.1"],
        "hard_cap_amount": 500.0,
    })
}

async fn upsert(conn: &mut PgConnection, input: &Value) -> Result<(Value, Value), ChangeError> {
    let (change, prepared) = prepare(conn, input).await?;
    let receipt = prepared.apply(conn, Uuid::now_v7(), Uuid::now_v7()).await?;
    assert_eq!(change.after["daily_cap_usd"], receipt["daily_cap_usd"]);
    assert_eq!(change.after["monthly_cap_usd"], receipt["monthly_cap_usd"]);
    Ok((change.before, change.after))
}

async fn snapshot_source(db: &PgPool) -> (i64, Value) {
    let (version, payload): (i64, Value) = sqlx::query_as(
        "SELECT version, owner_supply_config_payload(version) FROM owner_supply_config_sync",
    )
    .fetch_one(db)
    .await
    .unwrap();
    let source = payload["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|source| source["sourceId"] == SOURCE)
        .cloned()
        .unwrap();
    (version, source)
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn publishes_independent_windows_and_keeps_omitted_ones(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();

    // Without ceilings both keys are present and null.
    upsert(&mut conn, &usd_source()).await.unwrap();
    let (v0, source) = snapshot_source(&db).await;
    let keys = source.as_object().unwrap();
    assert!(keys.contains_key("dailyCapMicroUsd") && keys.contains_key("monthlyCapMicroUsd"));
    assert_eq!(source["dailyCapMicroUsd"], Value::Null);
    assert_eq!(source["monthlyCapMicroUsd"], Value::Null);

    let mut input = usd_source();
    input["daily_cap_usd"] = json!(12.345678);
    input["monthly_cap_usd"] = json!(300);
    let (before, after) = upsert(&mut conn, &input).await.unwrap();
    assert_eq!(before["daily_cap_usd"], Value::Null);
    assert_eq!(after["daily_cap_usd"], 12.345678);
    assert_eq!(after["monthly_cap_usd"], 300.0);
    let (v1, source) = snapshot_source(&db).await;
    assert!(v1 > v0, "a ceiling change republishes the snapshot");
    assert_eq!(source["dailyCapMicroUsd"], json!(12_345_678_i64));
    assert_eq!(source["monthlyCapMicroUsd"], json!(300_000_000_i64));
    assert!(source["dailyCapMicroUsd"].is_i64());

    // Omitting both windows keeps the stored ceilings and does not republish.
    let (before, after) = upsert(&mut conn, &usd_source()).await.unwrap();
    assert_eq!(before["daily_cap_usd"], 12.345678);
    assert_eq!(after["daily_cap_usd"], 12.345678);
    assert_eq!(after["monthly_cap_usd"], 300.0);
    let (v2, source) = snapshot_source(&db).await;
    assert_eq!(v2, v1);
    assert_eq!(source["dailyCapMicroUsd"], json!(12_345_678_i64));

    // An explicit null clears one window; the other is independent.
    let mut input = usd_source();
    input["daily_cap_usd"] = Value::Null;
    let (_, after) = upsert(&mut conn, &input).await.unwrap();
    assert_eq!(after["daily_cap_usd"], Value::Null);
    assert_eq!(after["monthly_cap_usd"], 300.0);
    let (v3, source) = snapshot_source(&db).await;
    assert!(v3 > v2);
    assert_eq!(source["dailyCapMicroUsd"], Value::Null);
    assert_eq!(source["monthlyCapMicroUsd"], json!(300_000_000_i64));

    // The owner read returns USD.
    let read = super::read_sources_flat(&mut conn, Some("pool_paid_api"))
        .await
        .unwrap();
    let row = read["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["source_id"] == SOURCE)
        .unwrap();
    assert_eq!(row["daily_cap_usd"], Value::Null);
    assert_eq!(row["monthly_cap_usd"], 300.0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn rejects_invalid_ceilings_before_any_write(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();
    for (field, value) in [
        ("daily_cap_usd", json!(0)),
        ("daily_cap_usd", json!(-1)),
        ("monthly_cap_usd", json!(0.0000001)),
        ("monthly_cap_usd", json!(1.0000005)),
        ("daily_cap_usd", json!(9_007_199_255_i64)),
        ("daily_cap_usd", json!("12")),
        // Below the per-request maximum of $0.025 nothing could ever run.
        ("daily_cap_usd", json!(0.02)),
    ] {
        let mut input = usd_source();
        input[field] = value.clone();
        assert!(
            matches!(prepare(&mut conn, &input).await, Err(ChangeError::Invalid)),
            "{field} = {value}"
        );
    }

    // Ceilings are spend limits and only fit USD pools.
    let free = json!({
        "action": "upsert_source",
        "pool_id": "pool_free_models",
        "provider": "openrouter_free",
        "source_kind": "free_upstream",
        "display_name": "Free",
        "models": ["openrouter/free"],
        "hard_cap_amount": 20,
        "daily_cap_usd": 1,
    });
    assert!(matches!(
        prepare(&mut conn, &free).await,
        Err(ChangeError::Invalid)
    ));

    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM owner_upstream_sources WHERE source_id = $1::uuid",
    )
    .bind(SOURCE)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn the_database_refuses_out_of_range_ceilings(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();
    upsert(&mut conn, &usd_source()).await.unwrap();
    for value in ["0", "9007199254.740992"] {
        let error = sqlx::query(
            "UPDATE owner_upstream_sources SET daily_cap_usd = $2::numeric WHERE source_id = $1::uuid",
        )
        .bind(SOURCE)
        .bind(value)
        .execute(&db)
        .await
        .unwrap_err();
        assert!(
            error.as_database_error().unwrap().is_check_violation(),
            "{value}"
        );
    }
}
