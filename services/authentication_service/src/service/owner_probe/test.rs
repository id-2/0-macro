use super::*;
use sqlx::{PgPool, Row};

#[sqlx::test]
async fn a_slow_statement_is_unmeasured_and_leaves_the_page_usable(db: PgPool) {
    let mut page = db.begin().await.unwrap();
    let slow = fetch(&mut page, sqlx::query("SELECT pg_sleep(30)")).await;
    assert!(slow.unwrap().is_none());

    let rows = fetch(&mut page, sqlx::query("SELECT 7 AS n"))
        .await
        .unwrap();
    assert_eq!(rows.unwrap()[0].get::<i32, _>("n"), 7);
    // The short limit must not outlive the statement it was set for.
    let timeout: String = sqlx::query("SHOW statement_timeout")
        .fetch_one(&mut *page)
        .await
        .unwrap()
        .get(0);
    assert_eq!(timeout, "0");
}

#[sqlx::test]
async fn a_broken_statement_is_an_error_not_a_timeout(db: PgPool) {
    let mut page = db.begin().await.unwrap();
    let result = fetch(&mut page, sqlx::query("SELECT * FROM no_such_table")).await;
    assert!(matches!(result, Err(ChangeError::Database(_))));
}

#[sqlx::test]
async fn an_old_transaction_has_no_budget_left_for_slow_statements(db: PgPool) {
    let mut page = db.begin().await.unwrap();
    // `now()` is fixed at the start of the transaction, so age it for real.
    sqlx::query("SELECT pg_sleep(14.5)")
        .execute(&mut *page)
        .await
        .unwrap();
    let started = std::time::Instant::now();

    let slow = fetch(&mut page, sqlx::query("SELECT pg_sleep(30)")).await;

    assert!(slow.unwrap().is_none());
    assert!(started.elapsed() < std::time::Duration::from_millis(1_500));
}
