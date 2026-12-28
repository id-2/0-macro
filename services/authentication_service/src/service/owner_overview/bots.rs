//! What everyone's bots spent on their own: routines and background work, not
//! the chats people have with them.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};

use super::{ChangeError, owner_probe, too_slow};

/// Name of this read in the overview's `view` field.
pub(super) const VIEW: &str = "bots_spend";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Period {
    #[serde(rename = "view")]
    _view: String,
    from: DateTime<Utc>,
    until: DateTime<Utc>,
}

impl Period {
    pub(super) fn parse(query: &Value) -> Result<Self, ChangeError> {
        let period = Self::deserialize(query).map_err(|_| ChangeError::Invalid)?;
        if period.from >= period.until {
            return Err(ChangeError::Invalid);
        }
        Ok(period)
    }
}

/// Calls without a price are counted apart, because `cost_usd` leaves them out.
pub(super) async fn spend(conn: &mut PgConnection, period: Period) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) AS calls,
                COALESCE(SUM(total), 0)::float8 AS cost_usd,
                COUNT(*) FILTER (WHERE total IS NULL) AS unpriced_calls
         FROM ai_usage
         WHERE feature = 'bot_background' AND created_at >= $1 AND created_at < $2",
    )
    .bind(period.from)
    .bind(period.until);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(too_slow());
    };
    let row = rows.first().ok_or(ChangeError::Invalid)?;
    Ok(json!({
        "calls": row.try_get::<i64, _>("calls")?,
        "cost_usd": row.try_get::<f64, _>("cost_usd")?,
        "unpriced_calls": row.try_get::<i64, _>("unpriced_calls")?,
        "source": ["ai_usage"],
    }))
}
