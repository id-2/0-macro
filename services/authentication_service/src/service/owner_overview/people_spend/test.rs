use super::*;
use sqlx::PgPool;

const ANNA: &str = "00000000-0000-7000-8000-0000000000a2";
const BORIS: &str = "00000000-0000-7000-8000-0000000000b2";

fn period(from: &str, until: &str) -> Value {
    json!({"view": VIEW, "from": from, "until": until})
}

async fn seeded(db: &PgPool) -> sqlx::pool::PoolConnection<sqlx::Postgres> {
    let mut conn = db.acquire().await.unwrap();
    sqlx::raw_sql(include_str!("../seed.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("seed.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
    conn
}

#[test]
fn a_period_needs_both_ends_in_order() {
    for query in [
        json!({"view": VIEW}),
        period("2026-12-02T00:00:00Z", "2026-12-01T00:00:00Z"),
        period("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z"),
        period("2026-12-01T00:00:00Z", "2027-01-01T00:00:01Z"),
        json!({"view": VIEW, "from": "2026-12-01T00:00:00Z", "until": "2026-12-02T00:00:00Z",
               "account_id": ANNA}),
    ] {
        assert!(matches!(
            super::super::check(&query),
            Err(ChangeError::Invalid)
        ));
    }
    assert!(super::super::check(&period("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z")).is_ok());
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn rows_name_people_and_add_up_to_everything_spent(db: PgPool) {
    let mut conn = seeded(&db).await;
    let page = super::super::read(
        &mut conn,
        period("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z"),
    )
    .await
    .unwrap();
    let items = page["items"].as_array().unwrap();
    let kinds: Vec<_> = items
        .iter()
        .map(|item| (item["kind"].as_str().unwrap(), item["account_id"].as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("person", Some(BORIS)),
            ("person", Some(ANNA)),
            ("unlinked", None)
        ]
    );

    let boris = &items[0];
    assert_eq!(boris["cost_usd"], 2.75);
    assert_eq!(boris["own_key_usd"], 0.75);
    assert!(boris["username"].is_null());
    let anna = &items[1];
    assert_eq!(anna["username"], "anna");
    // Browser time costs money but is not a call.
    assert_eq!(anna["calls"], 2);
    assert_eq!(anna["cost_usd"], 1.25);
    assert_eq!(anna["browser_usd"], 0.25);
    assert_eq!(anna["unpriced_calls"], 1);
    // Made before the profile was linked to an account.
    assert_eq!(items[2]["cost_usd"], 0.5);
    assert_eq!(items[2]["people"], 0);

    let listed: f64 = items
        .iter()
        .filter_map(|item| item["cost_usd"].as_f64())
        .sum();
    let recorded: f64 = sqlx::query_scalar(
        "SELECT SUM(total::float8) FROM ai_usage
         WHERE created_at >= '2026-12-01T00:00:00Z' AND created_at < '2027-01-01T00:00:00Z'",
    )
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(listed, recorded);
    assert!(!page.to_string().contains("example.test"), "no addresses");
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn people_past_the_list_are_added_up_in_one_row(db: PgPool) {
    let mut conn = seeded(&db).await;
    let asked = period("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    let page = read_listing(&mut conn, Period::parse(&asked).unwrap(), 1)
        .await
        .unwrap();
    let items = page["items"].as_array().unwrap();
    assert_eq!(items[0]["account_id"], BORIS);
    assert_eq!(items[1]["kind"], "rest");
    assert_eq!(items[1]["people"], 1);
    assert_eq!(items[1]["cost_usd"], 1.25);
    assert!(items[1]["account_id"].is_null());
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_period_without_calls_is_empty(db: PgPool) {
    let mut conn = seeded(&db).await;
    let page = super::super::read(
        &mut conn,
        period("2026-11-01T00:00:00Z", "2026-11-02T00:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(page["items"], json!([]));
}
