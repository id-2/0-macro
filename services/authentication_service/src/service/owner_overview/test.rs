use super::*;
use sqlx::PgPool;

#[test]
fn a_block_that_ran_out_of_time_is_unknown_not_zero() {
    assert_eq!(too_slow(), json!({"unknown": "too_slow"}));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn overview_counts_people_workspaces_usage_and_errors(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();

    let empty = read(&mut conn, json!({})).await.unwrap();
    assert_eq!(empty["window_hours"], DEFAULT_WINDOW_HOURS);
    assert_eq!(empty["models"]["calls"], 0);
    assert!(empty["models"]["cost_usd"].is_null());
    assert!(empty["people"]["last_seen_at"].is_null());

    sqlx::raw_sql(include_str!("seed.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
    let page = read(&mut conn, json!({"window_hours": 24})).await.unwrap();

    let people = &page["people"];
    assert_eq!(people["total"], 2);
    assert_eq!(people["pending"], 1);
    assert_eq!(people["created"], 1);
    assert_eq!(people["visited"], 1);
    assert_eq!(people["connected"], 1);
    assert_eq!(people["never_seen"], 1);

    let workspaces = &page["workspaces"];
    assert_eq!(workspaces["active"], 1);
    assert_eq!(workspaces["memberships"], 1);
    assert_eq!(workspaces["largest"][0]["name"], "Studio");
    assert_eq!(page["usernames"]["people"], 1);

    let models = &page["models"];
    assert_eq!(models["calls"], 2);
    assert_eq!(models["input_tokens"], 150);
    assert_eq!(models["cost_usd"], 0.5);
    // One answer had no recorded price: the total says so instead of hiding it.
    assert_eq!(models["unpriced_calls"], 1);
    assert_eq!(models["items"][0]["name"], "model-a");

    let incidents = &page["incidents"];
    let places: Vec<_> = incidents["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["place"].as_str(), item["username"].as_str()))
        .collect();
    assert_eq!(places.len(), 2);
    assert!(places.contains(&(Some("mail.receive"), Some("anna"))));
    assert!(places.contains(&(Some("integrations.imports"), Some("anna"))));
    let text = page.to_string();
    assert!(!text.contains("secret-value"), "error texts never surface");
    assert!(!text.contains("example.test"), "addresses never surface");
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn overview_rejects_unknown_fields_and_windows(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();
    for query in [
        json!({"window_hours": 0}),
        json!({"window_hours": MAX_WINDOW_HOURS + 1}),
        json!({"email": "anyone"}),
    ] {
        assert!(matches!(
            read(&mut conn, query).await,
            Err(ChangeError::Invalid)
        ));
    }
}
