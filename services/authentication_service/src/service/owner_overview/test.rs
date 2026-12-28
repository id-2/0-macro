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

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn bots_spend_counts_only_background_work_of_the_period(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    for (feature, age_hours, total) in [
        ("bot_background", 1, Some(0.5)),
        ("bot_background", 2, None),
        ("bot_background", 200, Some(9.0)),
        ("chat", 1, Some(4.0)),
    ] {
        sqlx::query(
            "INSERT INTO ai_usage(id,feature,user_id,model,input_tokens,output_tokens,created_at,total,count_usage)
             VALUES ($1,$2,'macro|bots@example.org','test-model',1,1,now()-make_interval(hours=>$3),$4::float8,true)",
        )
        .bind(Uuid::now_v7())
        .bind(feature)
        .bind(age_hours)
        .bind(total)
        .execute(&mut *conn)
        .await
        .unwrap();
    }
    let until = Utc::now();
    let from = until - Duration::hours(168);
    let query = json!({"view":"bots_spend","from":from,"until":until});
    assert!(check(&query).is_ok());
    let spend = read(&mut conn, query).await.unwrap();
    assert_eq!(spend["calls"], 2);
    assert_eq!(spend["cost_usd"], 0.5);
    assert_eq!(spend["unpriced_calls"], 1);
    // The sum is everyone's, so a person's filter must not look applied.
    for refused in [
        json!({"view":"bots_spend","from":from}),
        json!({"view":"bots_spend","from":until,"until":from}),
        json!({"view":"bots_spend","from":from,"until":until,"account_id":Uuid::now_v7()}),
    ] {
        assert!(matches!(check(&refused), Err(ChangeError::Invalid)));
    }
}
