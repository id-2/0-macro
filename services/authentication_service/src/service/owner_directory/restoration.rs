//! Reopening an account its person closed, while the closure's 30 days last.
//! Its routines and agent sessions were deleted with the closure and its keys
//! were revoked; none of them come back.

use super::{Change, ChangeError, PgConnection, Utc, Uuid, Value, json};
use crate::service::{
    account_lifecycle::{
        ClosureState, LifecycleError, SIGN_IN_DELETED, fetch_closure_in, restore_account_in_tx,
    },
    owner_membership::lock_busy,
    user::closure_work::work_unfinished,
};

/// What restoring `account_id` changes. Refused unless the account is closed
/// and still inside its restore window. Also refused for an account that never
/// finished activation, since restoring makes it active, and for one whose
/// sign-in user is gone. Busy until everything the closure ends has ended.
pub(super) async fn prepare(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Change, ChangeError> {
    let account = sqlx::query!(
        "SELECT status, activated_at FROM accounts WHERE id=$1 FOR UPDATE",
        account_id,
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(ChangeError::Missing)?;
    let closure = fetch_closure_in(conn, account_id)
        .await
        .map_err(change_error)?
        .ok_or(ChangeError::Conflict)?;
    if account.status != "closed"
        || account.activated_at.is_none()
        || closure.reason == SIGN_IN_DELETED
        || closure.state != ClosureState::Closed
        || Utc::now() >= closure.restore_deadline
    {
        return Err(ChangeError::Conflict);
    }
    if work_unfinished(conn, account_id, closure.generation).await? {
        return Err(ChangeError::Busy);
    }
    Ok(Change {
        target: account_id,
        before: json!({
            "status": account.status,
            "closed_at": closure.closed_at,
            "reason": closure.reason,
            "restore_deadline": closure.restore_deadline,
        }),
        after: json!({"status": "active"}),
    })
}

pub(super) async fn apply(
    conn: &mut PgConnection,
    owner: Uuid,
    account_id: Uuid,
) -> Result<Value, ChangeError> {
    let closure = restore_account_in_tx(conn, account_id, Some(owner))
        .await
        .map_err(change_error)?;
    Ok(json!({"account_id": account_id, "restored_at": closure.restored_at}))
}

fn change_error(error: LifecycleError) -> ChangeError {
    match error {
        // A step that ends the closed account's work holds the closure.
        LifecycleError::Database(error) if lock_busy(&error) => ChangeError::Busy,
        LifecycleError::Database(error) => error.into(),
        LifecycleError::AccountNotFound => ChangeError::Missing,
        LifecycleError::LastAdmin
        | LifecycleError::NotClosed
        | LifecycleError::RestoreWindowExpired
        | LifecycleError::AlreadyErased
        | LifecycleError::ErasureBlocked(_)
        | LifecycleError::StaleGeneration
        | LifecycleError::NotDue => ChangeError::Conflict,
    }
}
