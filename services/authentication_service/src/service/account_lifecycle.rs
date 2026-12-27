//! Account closure, restoration and 30-day erasure lifecycle (RX owner admin U8).
//!
//! Closing records intent before any tear-down runs and advances the account's
//! access generation. Every access check, key issuance and scheduled run reads
//! the generation, so work prepared before the closure cannot commit after it.
//! Restoration is allowed only inside the 30-day window and never restores
//! revoked keys or spending consents; erasure runs only at or after the
//! deadline for the current generation and must be receipted per service.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::service::{
    owner_admins::sources::{AdminSources, lock_admins},
    user::closure_work::expect_work,
};

#[cfg(test)]
mod test;

/// Days after closure during which an owner may restore the account.
pub const RESTORE_WINDOW_DAYS: i64 = 30;

/// Recorded closure state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureState {
    Closed,
    Restored,
    Erased,
}

impl ClosureState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Restored => "restored",
            Self::Erased => "erased",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "closed" => Some(Self::Closed),
            "restored" => Some(Self::Restored),
            "erased" => Some(Self::Erased),
            _ => None,
        }
    }
}

/// Why a lifecycle request was refused.
#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    #[error("account not found")]
    AccountNotFound,
    #[error("the account is the platform's last administrator")]
    LastAdmin,
    #[error("account is not closed")]
    NotClosed,
    #[error("the 30-day restore window has passed")]
    RestoreWindowExpired,
    #[error("account is already erased")]
    AlreadyErased,
    #[error("erasure is blocked: {0}")]
    ErasureBlocked(String),
    #[error("erasure requires the current closure generation")]
    StaleGeneration,
    #[error("erasure is not due before the restore deadline")]
    NotDue,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Durable closure record for an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountClosure {
    pub account_id: Uuid,
    pub state: ClosureState,
    pub generation: i64,
    pub reason: String,
    pub actor_account_id: Option<Uuid>,
    pub closed_at: DateTime<Utc>,
    pub restore_deadline: DateTime<Utc>,
    pub restored_at: Option<DateTime<Utc>>,
    pub erased_at: Option<DateTime<Utc>>,
    pub erasure_blocked_reason: Option<String>,
    pub erasure_review_at: Option<DateTime<Utc>>,
}

/// Result of closing an account (idempotent for a retried request).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedAccount {
    pub closure: AccountClosure,
    pub access_generation: i64,
    /// True when the account was already closed and nothing changed.
    pub already_closed: bool,
}

/// A single service's erasure receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasureReceipt {
    pub account_id: Uuid,
    pub generation: i64,
    pub service: String,
    pub outcome: String,
    pub detail: Option<String>,
    pub recorded_at: DateTime<Utc>,
}

/// Access-relevant view of an account for authorization checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountAccess {
    pub account_id: Uuid,
    pub status: String,
    pub access_generation: i64,
}

fn parse_closure(row: &sqlx::postgres::PgRow) -> Result<AccountClosure, LifecycleError> {
    let state: String = row.try_get("state")?;
    Ok(AccountClosure {
        account_id: row.try_get("account_id")?,
        state: ClosureState::parse(&state).unwrap_or(ClosureState::Closed),
        generation: row.try_get("generation")?,
        reason: row.try_get("reason")?,
        actor_account_id: row.try_get("actor_account_id")?,
        closed_at: row.try_get("closed_at")?,
        restore_deadline: row.try_get("restore_deadline")?,
        restored_at: row.try_get("restored_at")?,
        erased_at: row.try_get("erased_at")?,
        erasure_blocked_reason: row.try_get("erasure_blocked_reason")?,
        erasure_review_at: row.try_get("erasure_review_at")?,
    })
}

/// Closes the account inside a caller transaction: flips `accounts.status` to
/// `closed`, advances `access_generation` and records the closure row with a
/// 30-day restore deadline. Repeated closes return the existing closure.
async fn close_account_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    reason: &str,
    actor_account_id: Option<Uuid>,
) -> Result<ClosedAccount, LifecycleError> {
    let row = sqlx::query(
        r#"
        SELECT status, access_generation
        FROM accounts
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Err(LifecycleError::AccountNotFound);
    };
    let status: String = row.try_get("status")?;
    let access_generation: i64 = row.try_get("access_generation")?;

    if status == "closed" {
        let closure = fetch_closure_in(conn, account_id)
            .await?
            .ok_or(LifecycleError::NotClosed)?;
        return Ok(ClosedAccount {
            closure,
            access_generation,
            already_closed: true,
        });
    }

    let next_generation = access_generation + 1;
    sqlx::query(
        r#"
        UPDATE accounts
        SET status = 'closed', access_generation = $2
        WHERE id = $1
        "#,
    )
    .bind(account_id)
    .bind(next_generation)
    .execute(&mut *conn)
    .await?;

    let now = Utc::now();
    let deadline = now + chrono::Duration::days(RESTORE_WINDOW_DAYS);
    let closure_row = sqlx::query(
        r#"
        INSERT INTO account_closure (
            account_id, state, generation, reason, actor_account_id,
            closed_at, restore_deadline, updated_at
        )
        VALUES ($1, 'closed', $2, $3, $4, $5, $6, $5)
        ON CONFLICT (account_id) DO UPDATE SET
            state = 'closed',
            generation = EXCLUDED.generation,
            reason = EXCLUDED.reason,
            actor_account_id = EXCLUDED.actor_account_id,
            closed_at = EXCLUDED.closed_at,
            restore_deadline = EXCLUDED.restore_deadline,
            restored_at = NULL,
            erased_at = NULL,
            erasure_blocked_reason = NULL,
            erasure_review_at = NULL,
            updated_at = EXCLUDED.updated_at
        RETURNING account_id, state, generation, reason, actor_account_id,
                  closed_at, restore_deadline, restored_at, erased_at,
                  erasure_blocked_reason, erasure_review_at
        "#,
    )
    .bind(account_id)
    .bind(next_generation)
    .bind(reason)
    .bind(actor_account_id)
    .bind(now)
    .bind(deadline)
    .fetch_one(&mut *conn)
    .await?;
    let closure = parse_closure(&closure_row)?;
    audit_in(
        conn,
        account_id,
        next_generation,
        "closed",
        actor_account_id,
        Some(reason),
    )
    .await?;

    Ok(ClosedAccount {
        closure,
        access_generation: next_generation,
        already_closed: false,
    })
}

/// What closing does when no other administrator could open the owner console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastAdmin {
    /// Refuse with [`LifecycleError::LastAdmin`]: another one has to be added first.
    Refuse,
    /// Close anyway and report it: the person's sign-in is already gone, so
    /// keeping the account open would not keep the console reachable.
    Report,
}

/// Closes an account in its own transaction. Closing can take away an
/// administrator without going through the owner console, so it holds the
/// console's lock: of two administrators who close at once, the second is the
/// last one.
pub async fn close_account(
    db: &PgPool,
    admins: &AdminSources,
    account_id: Uuid,
    reason: &str,
    actor_account_id: Option<Uuid>,
    last_admin: LastAdmin,
) -> Result<ClosedAccount, LifecycleError> {
    let mut tx = db.begin().await?;
    lock_admins(&mut tx).await?;
    let is_last_admin = admins.is_last_admin(&mut tx, account_id).await?;
    if is_last_admin && last_admin == LastAdmin::Refuse {
        return Err(LifecycleError::LastAdmin);
    }
    let closed = close_account_in_tx(&mut tx, account_id, reason, actor_account_id).await?;
    if !closed.already_closed {
        expect_work(&mut tx, account_id, closed.closure.generation).await?;
    }
    tx.commit().await?;
    if is_last_admin {
        tracing::error!(account_id = %account_id, "the platform's last administrator account closed");
    }
    Ok(closed)
}

/// Restores a closed account inside the 30-day window. Advances the generation
/// again, so every token and operation from before the closure stays invalid,
/// and starts a new closure entry state so a later erase cannot reuse the old
/// generation. Refused after the deadline or once erased. While a step that ends
/// the account's work is running this fails with a lock timeout, so nothing is
/// deleted from an account that is already restored.
pub async fn restore_account_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    actor_account_id: Option<Uuid>,
) -> Result<AccountClosure, LifecycleError> {
    sqlx::query("SET LOCAL lock_timeout = '5s'")
        .execute(&mut *conn)
        .await?;
    let row = sqlx::query(
        r#"
        SELECT c.account_id, c.state, c.generation, c.reason, c.actor_account_id,
               c.closed_at, c.restore_deadline, c.restored_at, c.erased_at,
               c.erasure_blocked_reason, c.erasure_review_at, a.access_generation
        FROM account_closure c
        JOIN accounts a ON a.id = c.account_id
        WHERE c.account_id = $1
        FOR UPDATE OF c, a
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Err(LifecycleError::NotClosed);
    };
    let closure = parse_closure(&row)?;
    let access_generation: i64 = row.try_get("access_generation")?;

    if closure.state == ClosureState::Erased {
        return Err(LifecycleError::AlreadyErased);
    }
    if closure.state == ClosureState::Restored {
        return Ok(closure);
    }
    let now = Utc::now();
    if now >= closure.restore_deadline {
        audit_in(
            conn,
            account_id,
            access_generation,
            "restore_denied",
            actor_account_id,
            Some("window_expired"),
        )
        .await?;
        return Err(LifecycleError::RestoreWindowExpired);
    }

    let next_generation = access_generation + 1;
    sqlx::query(
        r#"
        UPDATE accounts
        SET status = 'active', access_generation = $2
        WHERE id = $1
        "#,
    )
    .bind(account_id)
    .bind(next_generation)
    .execute(&mut *conn)
    .await?;
    let updated = sqlx::query(
        r#"
        UPDATE account_closure
        SET state = 'restored',
            generation = $2,
            restored_at = $3,
            updated_at = $3
        WHERE account_id = $1
        RETURNING account_id, state, generation, reason, actor_account_id,
                  closed_at, restore_deadline, restored_at, erased_at,
                  erasure_blocked_reason, erasure_review_at
        "#,
    )
    .bind(account_id)
    .bind(next_generation)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;
    let closure = parse_closure(&updated)?;
    audit_in(
        conn,
        account_id,
        next_generation,
        "restored",
        actor_account_id,
        None,
    )
    .await?;
    Ok(closure)
}

/// Restores a closed account in its own transaction.
pub async fn restore_account(
    db: &PgPool,
    account_id: Uuid,
    actor_account_id: Option<Uuid>,
) -> Result<AccountClosure, LifecycleError> {
    let mut tx = db.begin().await?;
    let closure = restore_account_in_tx(&mut tx, account_id, actor_account_id).await?;
    tx.commit().await?;
    Ok(closure)
}

/// Why an account is closed once its sign-in user is deleted. Nobody could sign
/// in to it again, so it can't be restored.
pub const SIGN_IN_DELETED: &str = "fusionauth_delete_webhook";

/// Records on an account that is already closed that its sign-in user has been
/// deleted since. Returns whether the account was closed.
pub async fn record_sign_in_deleted(db: &PgPool, account_id: Uuid) -> Result<bool, LifecycleError> {
    let updated = sqlx::query(
        "UPDATE account_closure SET reason = $2, updated_at = now()
         WHERE account_id = $1 AND state = 'closed'",
    )
    .bind(account_id)
    .bind(SIGN_IN_DELETED)
    .execute(db)
    .await?;
    Ok(updated.rows_affected() > 0)
}

/// Reads an account's closure record in the caller's transaction.
pub(super) async fn fetch_closure_in(
    conn: &mut PgConnection,
    account_id: Uuid,
) -> Result<Option<AccountClosure>, LifecycleError> {
    let row = sqlx::query(
        r#"
        SELECT account_id, state, generation, reason, actor_account_id,
               closed_at, restore_deadline, restored_at, erased_at,
               erasure_blocked_reason, erasure_review_at
        FROM account_closure
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    row.as_ref().map(parse_closure).transpose()
}

/// Current closure record, if the account was ever closed.
pub async fn current_closure(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Option<AccountClosure>, LifecycleError> {
    let row = sqlx::query(
        r#"
        SELECT account_id, state, generation, reason, actor_account_id,
               closed_at, restore_deadline, restored_at, erased_at,
               erasure_blocked_reason, erasure_review_at
        FROM account_closure
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await?;
    row.as_ref().map(parse_closure).transpose()
}

/// Access state by account id.
pub async fn account_access(
    db: &PgPool,
    account_id: Uuid,
) -> Result<Option<AccountAccess>, LifecycleError> {
    let access = crate::service::account_state::read_access(db, account_id)
        .await
        .map_err(access_read_error)?;
    Ok(access.map(access_view))
}

/// Access state by the Rox profile id (`macro|<email>` / FusionAuth link).
pub async fn account_access_by_profile(
    db: &PgPool,
    user_profile_id: &str,
) -> Result<Option<AccountAccess>, LifecycleError> {
    let access = crate::service::account_state::read_access_by_profile(db, user_profile_id)
        .await
        .map_err(access_read_error)?;
    Ok(access.map(access_view))
}

/// Access state by the legacy numeric/string rox_user id.
pub async fn account_access_by_rox_user(
    db: &PgPool,
    rox_user_id: Uuid,
) -> Result<Option<AccountAccess>, LifecycleError> {
    let access = crate::service::account_state::read_access_by_rox_user(db, rox_user_id)
        .await
        .map_err(access_read_error)?;
    Ok(access.map(access_view))
}

fn access_read_error(error: crate::service::account_state::AccountStateError) -> LifecycleError {
    match error {
        crate::service::account_state::AccountStateError::Database(error) => {
            LifecycleError::Database(error)
        }
        other => LifecycleError::Database(sqlx::Error::Protocol(other.to_string())),
    }
}

fn access_view(access: crate::service::account_state::AccountAccessView) -> AccountAccess {
    AccountAccess {
        account_id: access.account_id,
        status: access.stage.as_str().to_owned(),
        access_generation: access.access_generation,
    }
}

async fn audit_in(
    conn: &mut PgConnection,
    account_id: Uuid,
    generation: i64,
    action: &str,
    actor_account_id: Option<Uuid>,
    detail: Option<&str>,
) -> Result<(), LifecycleError> {
    sqlx::query(
        r#"
        INSERT INTO account_lifecycle_audit
            (id, account_id, generation, action, actor_account_id, detail)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(account_id)
    .bind(generation)
    .bind(action)
    .bind(actor_account_id)
    .bind(detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Records one service's erasure outcome for a closure generation.
pub async fn record_erasure_receipt(
    conn: &mut PgConnection,
    account_id: Uuid,
    generation: i64,
    service: &str,
    outcome: &str,
    detail: Option<&str>,
) -> Result<(), LifecycleError> {
    sqlx::query(
        r#"
        INSERT INTO account_erasure_receipt
            (account_id, generation, service, outcome, detail)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (account_id, generation, service) DO UPDATE SET
            outcome = EXCLUDED.outcome,
            detail = EXCLUDED.detail,
            recorded_at = now()
        "#,
    )
    .bind(account_id)
    .bind(generation)
    .bind(service)
    .bind(outcome)
    .bind(detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Lists receipts for one generation.
pub async fn erasure_receipts(
    db: &PgPool,
    account_id: Uuid,
    generation: i64,
) -> Result<Vec<ErasureReceipt>, LifecycleError> {
    let rows = sqlx::query(
        r#"
        SELECT account_id, generation, service, outcome, detail, recorded_at
        FROM account_erasure_receipt
        WHERE account_id = $1 AND generation = $2
        ORDER BY service
        "#,
    )
    .bind(account_id)
    .bind(generation)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| ErasureReceipt {
            account_id: row.get("account_id"),
            generation: row.get("generation"),
            service: row.get("service"),
            outcome: row.get("outcome"),
            detail: row.get("detail"),
            recorded_at: row.get("recorded_at"),
        })
        .collect())
}

/// Marks erasure as blocked for the current generation with the reason and
/// review date shown to the owner.
pub async fn block_erasure(
    conn: &mut PgConnection,
    account_id: Uuid,
    generation: i64,
    reason: &str,
    review_at: Option<DateTime<Utc>>,
) -> Result<(), LifecycleError> {
    let result = sqlx::query(
        r#"
        UPDATE account_closure
        SET erasure_blocked_reason = $3,
            erasure_review_at = $4,
            updated_at = now()
        WHERE account_id = $1 AND generation = $2 AND state = 'closed'
        "#,
    )
    .bind(account_id)
    .bind(generation)
    .bind(reason)
    .bind(review_at)
    .execute(&mut *conn)
    .await?;
    if result.rows_affected() == 0 {
        return Err(LifecycleError::StaleGeneration);
    }
    audit_in(
        conn,
        account_id,
        generation,
        "erasure_blocked",
        None,
        Some(reason),
    )
    .await?;
    Ok(())
}

/// Closures whose 30-day deadline has passed and which are still closed.
pub async fn erasure_due(
    db: &PgPool,
    now: DateTime<Utc>,
) -> Result<Vec<AccountClosure>, LifecycleError> {
    let rows = sqlx::query(
        r#"
        SELECT account_id, state, generation, reason, actor_account_id,
               closed_at, restore_deadline, restored_at, erased_at,
               erasure_blocked_reason, erasure_review_at
        FROM account_closure
        WHERE state = 'closed' AND restore_deadline <= $1
        ORDER BY restore_deadline, account_id
        "#,
    )
    .bind(now)
    .fetch_all(db)
    .await?;
    rows.iter().map(parse_closure).collect()
}

/// Marks a closure erased only when it is still closed at the same generation,
/// the deadline has passed and no blocker remains. Refuses otherwise.
pub async fn mark_erased_in_tx(
    conn: &mut PgConnection,
    account_id: Uuid,
    expected_generation: i64,
    now: DateTime<Utc>,
) -> Result<AccountClosure, LifecycleError> {
    let row = sqlx::query(
        r#"
        SELECT account_id, state, generation, reason, actor_account_id,
               closed_at, restore_deadline, restored_at, erased_at,
               erasure_blocked_reason, erasure_review_at
        FROM account_closure
        WHERE account_id = $1
        FOR UPDATE
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Err(LifecycleError::NotClosed);
    };
    let closure = parse_closure(&row)?;
    if closure.state == ClosureState::Erased {
        return Err(LifecycleError::AlreadyErased);
    }
    if closure.state != ClosureState::Closed {
        return Err(LifecycleError::NotClosed);
    }
    if closure.generation != expected_generation {
        return Err(LifecycleError::StaleGeneration);
    }
    if now < closure.restore_deadline {
        return Err(LifecycleError::NotDue);
    }
    if let Some(reason) = &closure.erasure_blocked_reason {
        return Err(LifecycleError::ErasureBlocked(reason.clone()));
    }

    let updated = sqlx::query(
        r#"
        UPDATE account_closure
        SET state = 'erased', erased_at = $2, updated_at = $2
        WHERE account_id = $1
        RETURNING account_id, state, generation, reason, actor_account_id,
                  closed_at, restore_deadline, restored_at, erased_at,
                  erasure_blocked_reason, erasure_review_at
        "#,
    )
    .bind(account_id)
    .bind(now)
    .fetch_one(&mut *conn)
    .await?;
    let closure = parse_closure(&updated)?;
    audit_in(conn, account_id, closure.generation, "erased", None, None).await?;
    Ok(closure)
}
