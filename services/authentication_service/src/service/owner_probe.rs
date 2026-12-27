//! Bounded reads for owner pages that summarize whole tables.
//!
//! These pages must never compete with people's requests, so each statement
//! gets a short timeout inside its own savepoint. A statement that runs out of
//! time leaves the page's transaction usable and reads as "not measured".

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

/// Rows of `query`, or `None` when it exceeded the per-statement limit.
pub(crate) async fn fetch<'q>(
    conn: &mut PgConnection,
    query: Query<'q, Postgres, PgArguments>,
) -> Result<Option<Vec<PgRow>>, ChangeError> {
    let mut savepoint = conn.begin().await.map_err(ChangeError::Database)?;
    sqlx::query("SET LOCAL statement_timeout = '2s'")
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
