use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::*;

async fn test_pool() -> Option<PgPool> {
    let database_url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPool::connect(&database_url).await.ok()?;
    Some(pool)
}

async fn seed_account(db: &PgPool, status: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id, status, plan_tier) VALUES ($1, $2, 'rox_pilot')")
        .bind(id)
        .bind(status)
        .execute(db)
        .await
        .unwrap();
    id
}

async fn cleanup(db: &PgPool, id: Uuid) {
    for table in [
        "account_lifecycle_audit",
        "account_erasure_receipt",
        "account_closure",
    ] {
        let sql = format!("DELETE FROM {table} WHERE account_id = $1");
        let _ = sqlx::query(&sql).bind(id).execute(db).await;
    }
    let _ = sqlx::query("DELETE FROM accounts WHERE id = $1")
        .bind(id)
        .execute(db)
        .await;
}

#[tokio::test]
async fn close_restore_cycle_advances_generation_and_refuses_after_window() {
    let Some(db) = test_pool().await else {
        return;
    };
    let id = seed_account(&db, "active").await;
    let closed = close_account(
        &db,
        &AdminSources::default(),
        id,
        "self_delete",
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
    assert!(!closed.already_closed);
    assert_eq!(closed.access_generation, 1);
    assert_eq!(closed.closure.state, ClosureState::Closed);

    let retry = close_account(
        &db,
        &AdminSources::default(),
        id,
        "self_delete",
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
    assert!(retry.already_closed);
    assert_eq!(retry.access_generation, 1);

    let restored = restore_account(&db, id, None).await.unwrap();
    assert_eq!(restored.state, ClosureState::Restored);
    assert_eq!(restored.generation, 2);
    assert_eq!(
        account_access(&db, id)
            .await
            .unwrap()
            .unwrap()
            .access_generation,
        2
    );

    // Close again, then move the deadline into the past: restore must be refused.
    let again = close_account(
        &db,
        &AdminSources::default(),
        id,
        "owner_action",
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
    assert_eq!(again.access_generation, 3);
    sqlx::query("UPDATE account_closure SET restore_deadline = $2 WHERE account_id = $1")
        .bind(id)
        .bind(Utc::now() - Duration::hours(1))
        .execute(&db)
        .await
        .unwrap();
    let err = restore_account(&db, id, None).await.unwrap_err();
    assert!(matches!(err, LifecycleError::RestoreWindowExpired));

    cleanup(&db, id).await;
}

#[tokio::test]
async fn erasure_requires_current_generation_deadline_and_no_block() {
    let Some(db) = test_pool().await else {
        return;
    };
    let id = seed_account(&db, "active").await;
    close_account(
        &db,
        &AdminSources::default(),
        id,
        "self_delete",
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();

    // Before the deadline: not due.
    let mut tx = db.begin().await.unwrap();
    let err = mark_erased_in_tx(&mut tx, id, 1, Utc::now())
        .await
        .unwrap_err();
    assert!(matches!(err, LifecycleError::NotDue));
    tx.rollback().await.unwrap();

    sqlx::query("UPDATE account_closure SET restore_deadline = $2 WHERE account_id = $1")
        .bind(id)
        .bind(Utc::now() - Duration::hours(1))
        .execute(&db)
        .await
        .unwrap();

    // Stale generation refused.
    let mut tx = db.begin().await.unwrap();
    assert!(matches!(
        mark_erased_in_tx(&mut tx, id, 0, Utc::now()).await,
        Err(LifecycleError::StaleGeneration)
    ));
    tx.rollback().await.unwrap();

    // Blocking with a reason prevents erasure until cleared.
    let mut tx = db.begin().await.unwrap();
    block_erasure(&mut tx, id, 1, "shared drive not transferred", None)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let mut tx = db.begin().await.unwrap();
    assert!(matches!(
        mark_erased_in_tx(&mut tx, id, 1, Utc::now()).await,
        Err(LifecycleError::ErasureBlocked(_))
    ));
    tx.rollback().await.unwrap();

    sqlx::query("UPDATE account_closure SET erasure_blocked_reason = NULL WHERE account_id = $1")
        .bind(id)
        .execute(&db)
        .await
        .unwrap();

    let mut tx = db.begin().await.unwrap();
    let erased = mark_erased_in_tx(&mut tx, id, 1, Utc::now()).await.unwrap();
    record_erasure_receipt(&mut tx, id, 1, "documents", "erased", None)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(erased.state, ClosureState::Erased);
    let mut receipts = erasure_receipts(&db, id, 1).await.unwrap();
    // Closing left its own three, for the work it still has to end.
    assert_eq!(receipts.len(), 4);
    receipts.retain(|receipt| receipt.service == "documents");
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].outcome, "erased");

    // A repeated (delayed) webhook cannot erase or restore an erased account.
    assert!(matches!(
        restore_account(&db, id, None).await,
        Err(LifecycleError::AlreadyErased)
    ));

    cleanup(&db, id).await;
}

#[tokio::test]
async fn listing_due_erasures_only_includes_past_deadline_closed_accounts() {
    let Some(db) = test_pool().await else {
        return;
    };
    let id = seed_account(&db, "active").await;
    close_account(
        &db,
        &AdminSources::default(),
        id,
        "self_delete",
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
    let due = erasure_due(&db, Utc::now()).await.unwrap();
    assert!(due.iter().all(|c| c.account_id != id));

    sqlx::query("UPDATE account_closure SET restore_deadline = $2 WHERE account_id = $1")
        .bind(id)
        .bind(Utc::now() - Duration::hours(1))
        .execute(&db)
        .await
        .unwrap();
    let due = erasure_due(&db, Utc::now()).await.unwrap();
    assert!(due.iter().any(|c| c.account_id == id && c.generation == 1));

    cleanup(&db, id).await;
}
