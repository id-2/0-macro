use super::*;
use chrono::Duration;
use sqlx::PgPool;

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_cut_list_says_it_is_cut(db: PgPool) {
    let mut conn = db.acquire().await.unwrap();
    sqlx::raw_sql(include_str!("../owner_overview/seed.sql"))
        .execute(&mut *conn)
        .await
        .unwrap();
    let since = Utc::now() - Duration::hours(24);

    let cut = read(&mut conn, since, 1).await.unwrap();
    assert_eq!(cut["items"].as_array().unwrap().len(), 1);
    assert_eq!(cut["truncated"], true);

    let full = read(&mut conn, since, 50).await.unwrap();
    assert_eq!(full["items"].as_array().unwrap().len(), 2);
    assert_eq!(full["truncated"], false);
}
