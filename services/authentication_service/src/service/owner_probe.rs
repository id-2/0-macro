//! Bounded reads for owner pages that summarize whole tables.
//!
//! These pages must never compete with people's requests, so each statement
//! gets a short timeout inside its own savepoint, and all statements of one
//! transaction share a budget. A statement that runs out of time leaves the
//! page's transaction usable and reads as "not measured".

use sqlx::{
    Acquire, PgConnection, Postgres,
    postgres::{PgArguments, PgRow},
    query::Query,
};

use super::owner_change::ChangeError;

#[cfg(test)]
mod test;

/// Reason shown for a block whose statement ran out of time.
pub(crate) const TOO_SLOW: &str = "too_slow";
/// `query_canceled`: what Postgres raises when `statement_timeout` fires.
const QUERY_CANCELED: &str = "57014";

/// Longest one statement may run, in milliseconds.
const STATEMENT_LIMIT_MS: i32 = 2_000;
/// Longest all probes of one transaction may run together, in milliseconds.
const PAGE_BUDGET_MS: i32 = 15_000;

/// Rows of `query`, or `None` when it exceeded the per-statement limit or the
/// page's budget. `now()` is when the transaction began, so a page needs no
/// clock of its own.
pub(crate) async fn fetch<'q>(
    conn: &mut PgConnection,
    query: Query<'q, Postgres, PgArguments>,
) -> Result<Option<Vec<PgRow>>, ChangeError> {
    let mut savepoint = conn.begin().await.map_err(ChangeError::Database)?;
    sqlx::query(
        "SELECT set_config('statement_timeout', GREATEST(1, LEAST(
             $1::float8,
             $2::float8 - EXTRACT(EPOCH FROM clock_timestamp() - now())::float8 * 1000
         ))::int::text, true)",
    )
    .bind(f64::from(STATEMENT_LIMIT_MS))
    .bind(f64::from(PAGE_BUDGET_MS))
    .execute(&mut *savepoint)
    .await
    .map_err(ChangeError::Database)?;
    let rows = query.fetch_all(&mut *savepoint).await;
    // Reads only, so rolling back loses nothing and restores the page's own
    // timeout; releasing the savepoint would keep this one.
    savepoint.rollback().await.map_err(ChangeError::Database)?;
    match rows {
        Ok(rows) => Ok(Some(rows)),
        Err(error)
            if error
                .as_database_error()
                .and_then(|error| error.code())
                .is_some_and(|code| code == QUERY_CANCELED) =>
        {
            Ok(None)
        }
        Err(error) => Err(ChangeError::Database(error)),
    }
}
