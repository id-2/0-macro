//! What everyone's bots spent on their own: routines and background work, not
//! the chats people have with them.

use chrono::{DateTime, Utc};
use sqlx::Row;

use super::{ChangeError, PgConnection, Value, json};
use crate::service::owner_probe;

/// Calls without a price are counted apart, because `cost_usd` leaves them out.
pub(super) async fn spend(
    conn: &mut PgConnection,
    from: Option<DateTime<Utc>>,
    until: Option<DateTime<Utc>>,
) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) AS calls,
                COALESCE(SUM(total), 0)::float8 AS cost_usd,
                COUNT(*) FILTER (WHERE total IS NULL) AS unpriced_calls
         FROM ai_usage
         WHERE feature = 'bot_background'
           AND ($1::timestamptz IS NULL OR created_at >= $1)
           AND ($2::timestamptz IS NULL OR created_at < $2)",
    )
    .bind(from)
    .bind(until);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(json!({"unknown": owner_probe::TOO_SLOW}));
    };
    let row = rows.first().ok_or(ChangeError::Invalid)?;
    Ok(json!({
        "calls": row.try_get::<i64, _>("calls")?,
        "cost_usd": row.try_get::<f64, _>("cost_usd")?,
        "unpriced_calls": row.try_get::<i64, _>("unpriced_calls")?,
        "source": ["ai_usage"],
    }))
}
