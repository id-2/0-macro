//! Runtime tests for the owner service control map (no compile-time query
//! macros). Each database test returns early when `DATABASE_URL` is unset,
//! mirroring the reporting suite. Tests need the quota tables from
//! `20261211000500_rox_storage_quotas_and_drive.sql`; the map itself probes
//! every source table and degrades when one is absent, so no new migration
//! was required.

use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use user_quota::storage_quota::TEAM_BASE_QUOTA_BYTES;
use uuid::Uuid;

use super::*;

async fn test_pool() -> Option<PgPool> {
    let database_url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPool::connect(&database_url).await.ok()?;
    Some(pool)
}

fn map_input(service: Option<&str>, team_id: Option<Uuid>) -> Value {
    json!({"service": service, "team_id": team_id, "window_hours": 24})
}

fn row_by_id<'a>(map: &'a Value, service: &str) -> &'a Value {
    map["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["service"] == service)
        .unwrap_or_else(|| panic!("missing service row {service}"))
}

#[test]
fn unknown_scenarios_do_not_hide_a_working_service() {
    let row = json!({"observed": {"state": "unknown"}});
    let states = |states: &[&str]| -> Vec<Value> {
        states.iter().map(|state| json!({"state": state})).collect()
    };
    assert_eq!(rollup(&row, &states(&[])), "unknown");
    assert_eq!(rollup(&row, &states(&["unknown", "idle"])), "idle");
    assert_eq!(
        rollup(&row, &states(&["unknown", "available"])),
        "available"
    );
    assert_eq!(rollup(&row, &states(&["available", "failing"])), "failing");
    let own = json!({"observed": {"state": "degraded"}});
    assert_eq!(rollup(&own, &states(&["available"])), "degraded");
}

/// Queue states that are not `observed`/`empty` must never carry a zero age:
/// unknown stays unknown, it is not reported as no lag.
#[test]
fn missing_queue_is_not_zero_lag() {
    let missing = queue_state(None, None);
    assert_eq!(missing["state"], Value::String("missing".to_owned()));
    assert!(missing["oldest_age_secs"].is_null());

    let unknown_age = queue_state(
        Some(PendingQueue {
            pending: 3,
            oldest_age_secs: None,
        }),
        None,
    );
    assert_eq!(unknown_age["state"], Value::String("unknown".to_owned()));
    assert!(unknown_age["oldest_age_secs"].is_null());

    let empty = queue_state(
        Some(PendingQueue {
            pending: 0,
            oldest_age_secs: None,
        }),
        None,
    );
    assert_eq!(empty["state"], Value::String("empty".to_owned()));

    let observed = queue_state(
        Some(PendingQueue {
            pending: 2,
            oldest_age_secs: Some(90),
        }),
        None,
    );
    assert_eq!(observed["state"], Value::String("observed".to_owned()));
    assert_eq!(observed["oldest_age_secs"], json!(90));
}

#[tokio::test]
async fn services_map_marks_command_vs_observation_only() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let mut conn = pool.acquire().await.unwrap();
    let map = read(&mut conn, map_input(None, None)).await.unwrap();

    let ids: Vec<&str> = map["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["service"].as_str().unwrap())
        .collect();
    for expected in [
        "auth",
        "teams",
        "files",
        "mail",
        "calendar",
        "tasks",
        "passwords",
        "calls",
        "comms",
        "agents",
        "api",
        "search",
        "integrations",
        "gateway",
        "infra",
    ] {
        assert!(ids.contains(&expected), "missing row {expected}");
    }

    let files = row_by_id(&map, "files");
    let commands = files["supported_commands"].as_array().unwrap();
    assert_eq!(commands.len(), 1);
    assert_eq!(
        commands[0]["id"],
        Value::String(SET_CONTRIBUTION_CAP.to_owned())
    );
    for field in ["unit", "scope", "confirmation", "expected_effect"] {
        assert!(
            commands[0][field]
                .as_str()
                .is_some_and(|text| !text.is_empty()),
            "command field {field} must be documented"
        );
    }
    assert!(files.get("observation_only").is_none());

    for service in ["calendar", "search", "gateway"] {
        let row = row_by_id(&map, service);
        assert_eq!(
            row["supported_commands"],
            Value::Array(Vec::new()),
            "{service} must not advertise executors"
        );
        assert!(
            row["observation_only"]["reason"]
                .as_str()
                .is_some_and(|reason| !reason.is_empty()),
            "{service} must explain why it is observation-only"
        );
    }

    for row in map["rows"].as_array().unwrap() {
        let queue = &row["queue"];
        let state = queue["state"].as_str().unwrap();
        if state == "missing" || state == "unknown" {
            assert!(
                queue["oldest_age_secs"].is_null(),
                "service {}: unknown lag must stay null, not zero",
                row["service"]
            );
        }
    }
}

#[tokio::test]
async fn services_read_rejects_unknown_service_and_window() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let mut conn = pool.acquire().await.unwrap();
    assert!(matches!(
        read(&mut conn, json!({"service": "nope"})).await,
        Err(ChangeError::Invalid)
    ));
    assert!(matches!(
        read(&mut conn, json!({"window_hours": 0})).await,
        Err(ChangeError::Invalid)
    ));
    assert!(matches!(
        read(&mut conn, json!({"window_hours": 1000})).await,
        Err(ChangeError::Invalid)
    ));
}

#[tokio::test]
async fn services_prepare_refuses_without_explicit_confirmation() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let mut conn = pool.acquire().await.unwrap();
    let team_id = Uuid::now_v7();
    let account_id = Uuid::now_v7();
    let base = json!({
        "action": SET_CONTRIBUTION_CAP,
        "team_id": team_id,
        "account_id": account_id,
        "cap_bytes": 1000,
    });
    // Unknown actions and a missing confirmation flag both refuse.
    assert!(matches!(
        prepare(&mut conn, &json!({"action": "files.reboot_everything"})).await,
        Err(ChangeError::Invalid)
    ));
    let mut unconfirmed = base.clone();
    unconfirmed["confirm"] = json!(false);
    assert!(matches!(
        prepare(&mut conn, &unconfirmed).await,
        Err(ChangeError::Invalid)
    ));
    let mut negative = base.clone();
    negative["confirm"] = json!(true);
    negative["cap_bytes"] = json!(-1);
    assert!(matches!(
        prepare(&mut conn, &negative).await,
        Err(ChangeError::Invalid)
    ));
}

/// AE15 at the owner command layer: lowering a member contribution below the
/// covered team usage enters deficit mode (writes blocked, data untouched,
/// personal writes unaffected); raising it back recovers.
#[tokio::test]
async fn lowering_contribution_blocks_team_growth_without_deleting_data() {
    let Some(pool) = test_pool().await else {
        return;
    };
    if !table_exists_now(&pool, "team_storage_contributions").await {
        return;
    }
    let team_id = Uuid::now_v7();
    let member_id = Uuid::now_v7();
    let owner_id = Uuid::now_v7();
    seed_quota_fixture(&pool, team_id, member_id).await;
    seed_pool_row(&pool).await;

    let mut conn = pool.acquire().await.unwrap();
    let used_before: i64 = team_used_bytes(&mut conn, team_id).await;

    // Lower the only contribution far below the covered usage.
    let input = json!({
        "action": SET_CONTRIBUTION_CAP,
        "team_id": team_id,
        "account_id": member_id,
        "cap_bytes": 1_000,
        "confirm": true,
    });
    let change = preview(&mut conn, &input).await.unwrap();
    assert_eq!(change.target, team_id);
    assert!(change.after["predicted_deficit_bytes"].as_i64().unwrap() > 0);
    assert_eq!(change.after["team_writes"], json!("blocked"));
    assert_eq!(change.after["members_untouched"], json!(true));

    let receipt = execute(&mut conn, owner_id, Uuid::now_v7(), &input)
        .await
        .unwrap();
    assert!(receipt["team_deficit_bytes"].as_i64().unwrap() > 0);
    assert_eq!(receipt["team_writes_blocked"], json!(true));

    // Existing team bytes are untouched by the deficit transition.
    assert_eq!(team_used_bytes(&mut conn, team_id).await, used_before);

    // Recovery: restoring the contribution clears the deficit and reopens writes.
    let restore = json!({
        "action": SET_CONTRIBUTION_CAP,
        "team_id": team_id,
        "account_id": member_id,
        "cap_bytes": 1_000_000_000_000i64,
        "confirm": true,
    });
    let restored = execute(&mut conn, owner_id, Uuid::now_v7(), &restore)
        .await
        .unwrap();
    assert_eq!(restored["team_deficit_bytes"], json!(0));
    assert_eq!(restored["team_writes_blocked"], json!(false));
    assert_eq!(team_used_bytes(&mut conn, team_id).await, used_before);

    cleanup_quota_fixture(&pool, team_id, member_id).await;
}

async fn table_exists_now(pool: &PgPool, table: &str) -> bool {
    sqlx::query("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(pool)
        .await
        .ok()
        .and_then(|row| row.try_get::<bool, _>(0).ok())
        .unwrap_or(false)
}

async fn team_used_bytes(conn: &mut sqlx::PgConnection, team_id: Uuid) -> i64 {
    sqlx::query(
        "SELECT used_bytes FROM storage_accounts WHERE owner_kind = 'team' AND owner_id = $1",
    )
    .bind(team_id)
    .fetch_one(&mut *conn)
    .await
    .unwrap()
    .try_get::<i64, _>("used_bytes")
    .unwrap()
}

/// One member funds a team whose usage exceeds the base quota, mirroring the
/// AE15 setup: shared disk occupied, then the contribution is lowered.
async fn seed_quota_fixture(pool: &PgPool, team_id: Uuid, member_id: Uuid) {
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')")
        .bind(member_id)
        .execute(pool)
        .await
        .unwrap();
    // Shared disk occupied past the base quota: used = B + 50_000, covered by
    // the member's 1 TB contribution (50_000 allocated). Lowering the cap
    // below 50_000 must therefore enter deficit mode without deleting bytes.
    sqlx::query(
        "INSERT INTO storage_accounts (owner_kind, owner_id, quota_bytes, used_bytes)
         VALUES ('team', $1, $2, $3), ('account', $4, 1000000000000, 1000)",
    )
    .bind(team_id)
    .bind(TEAM_BASE_QUOTA_BYTES)
    .bind(TEAM_BASE_QUOTA_BYTES + 50_000)
    .bind(member_id)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO team_storage_contributions
         (account_id, team_id, consented_cap_bytes, allocated_bytes)
         VALUES ($1, $2, 1000000000000, 50000)",
    )
    .bind(member_id)
    .bind(team_id)
    .execute(pool)
    .await
    .unwrap();
}

/// A fresh healthy pool row keeps the write-rejection assertions about the
/// deficit cause instead of pool freshness. Pre-existing rows are reused.
async fn seed_pool_row(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO physical_pool_state
         (pool_id, limit_bytes, usage_bytes, safety_margin_bytes, reserved_bytes, observed_at)
         VALUES ('primary', 100000000000000, 100000, 0, 0, now())
         ON CONFLICT (pool_id) DO NOTHING",
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn cleanup_quota_fixture(pool: &PgPool, team_id: Uuid, member_id: Uuid) {
    let _ = sqlx::query("DELETE FROM storage_reservations WHERE owner_id = $1")
        .bind(team_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM storage_reservations WHERE owner_id = $1")
        .bind(member_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM team_storage_contributions WHERE team_id = $1")
        .bind(team_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM storage_accounts WHERE owner_id = $1 OR owner_id = $2")
        .bind(team_id)
        .bind(member_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(member_id)
        .execute(pool)
        .await;
}
