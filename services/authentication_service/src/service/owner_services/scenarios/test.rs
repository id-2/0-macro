use super::*;
use chrono::Duration;
use sqlx::PgPool;

#[test]
fn unmeasured_and_quiet_are_never_failures() {
    assert_eq!(state(None, None), "unknown");
    assert_eq!(state(None, Some(3)), "unknown");
    assert_eq!(state(Some(0), None), "idle");
    assert_eq!(state(Some(0), Some(0)), "idle");
    assert_eq!(state(Some(4), None), "available");
    assert_eq!(state(Some(4), Some(1)), "degraded");
    assert_eq!(state(Some(0), Some(1)), "failing");
}

async fn scenario(conn: &mut PgConnection, service: &str, id: &str) -> Value {
    read(conn, service, Utc::now() - Duration::hours(24))
        .await
        .unwrap()
        .into_iter()
        .find(|item| item["id"] == id)
        .unwrap()
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn scenarios_tell_imap_apart_from_sending(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();

    // Every probe must run against the real schema, and a fresh install is
    // quiet: nothing is broken and nothing is claimed to work.
    for item in SCENARIOS {
        let probed = probe(&mut conn, item, Utc::now() - Duration::hours(24))
            .await
            .unwrap();
        assert_eq!(probed["state"], "idle", "{}: {probed}", item.id);
        assert!(probed["last_ok_at"].is_null(), "{}", item.id);
    }

    sqlx::raw_sql(include_str!("../../owner_overview/seed.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO email_send_attempts (user_id, link_id, attempt_id, sent)
         SELECT rox_id, id, $1, TRUE FROM email_links",
    )
    .bind(uuid::Uuid::now_v7())
    .execute(&mut *conn)
    .await
    .unwrap();

    let imap = scenario(&mut conn, "mail", "mail.receive_imap").await;
    assert_eq!(imap["state"], "failing");
    assert_eq!(imap["errors"], 1);
    let send = scenario(&mut conn, "mail", "mail.send").await;
    assert_eq!(send["state"], "available");
    assert_eq!(send["operations"], 1);
    let gmail = scenario(&mut conn, "mail", "mail.receive_gmail").await;
    assert_eq!(gmail["state"], "idle");

    let calls = scenario(&mut conn, "agents", "agents.model_calls").await;
    assert_eq!(calls["operations"], 2);
    assert_eq!(calls["p50_ms"], 600);
    // ai_usage has no failed calls, so their number is not measured, not 0.
    assert!(calls["errors"].is_null());

    let search = scenario(&mut conn, "search", "search.queries").await;
    assert_eq!(search["state"], "unknown");
    assert_eq!(search["reason"], "not_recorded");
}
