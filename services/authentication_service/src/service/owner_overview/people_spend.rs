//! Who spent what over a period, across the whole product.
//!
//! A call belongs to the account its profile was linked to when it was made,
//! the same rule as the usage ledger's. Calls no account can be named for are
//! one row of their own, so the rows always add up to the total.

use ai_usage_core::BROWSER_TIME;
use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

use super::{ChangeError, owner_probe, too_slow};

#[cfg(test)]
mod test;

/// Name of this read in the overview's `view` field.
pub(super) const VIEW: &str = "people_spend";
/// Accounts listed one by one; the rest are added up in one row.
const LISTED: i64 = 100;
/// Longest period added up. Every call in it is read, so a longer one would
/// only run into the time limit.
const LONGEST: TimeDelta = TimeDelta::days(31);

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
        if period.from >= period.until || period.until - period.from > LONGEST {
            return Err(ChangeError::Invalid);
        }
        Ok(period)
    }
}

pub(super) async fn read(conn: &mut PgConnection, period: Period) -> Result<Value, ChangeError> {
    read_listing(conn, period, LISTED).await
}

async fn read_listing(
    conn: &mut PgConnection,
    period: Period,
    listed: i64,
) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        r#"WITH person AS (
             SELECT h.account_id,
                    COUNT(*) FILTER (WHERE u.model <> $3) AS calls,
                    SUM(u.input_tokens)::bigint AS input_tokens,
                    SUM(u.output_tokens)::bigint AS output_tokens,
                    SUM(u.total::float8) AS cost_usd,
                    SUM(u.total::float8) FILTER (WHERE u.model = $3) AS browser_usd,
                    SUM(u.total::float8) FILTER (WHERE u.agent_api_key_id IS NOT NULL)
                        AS own_key_usd,
                    COUNT(*) FILTER (WHERE u.total IS NULL) AS unpriced_calls
             FROM ai_usage u
             LEFT JOIN owner_profile_history h ON h.user_profile_id = u.user_id
                 AND h.valid_from <= u.created_at
                 AND (h.valid_until IS NULL OR u.created_at < h.valid_until)
             WHERE u.created_at >= $1 AND u.created_at < $2
             GROUP BY h.account_id
         ), placed AS (
             SELECT *, CASE
                 WHEN account_id IS NULL THEN 'unlinked'
                 WHEN ROW_NUMBER() OVER (
                     PARTITION BY account_id IS NULL
                     ORDER BY cost_usd DESC NULLS LAST, calls DESC, account_id
                 ) <= $4 THEN 'person'
                 ELSE 'rest' END AS kind
             FROM person
         ), listed AS (
             SELECT kind, CASE WHEN kind = 'person' THEN account_id END AS account_id,
                    COUNT(account_id) AS people,
                    SUM(calls)::bigint AS calls,
                    SUM(input_tokens)::bigint AS input_tokens,
                    SUM(output_tokens)::bigint AS output_tokens,
                    SUM(cost_usd) AS cost_usd,
                    COALESCE(SUM(browser_usd), 0) AS browser_usd,
                    COALESCE(SUM(own_key_usd), 0) AS own_key_usd,
                    SUM(unpriced_calls)::bigint AS unpriced_calls
             FROM placed GROUP BY 1, 2
         )
         SELECT listed.*, handle.normalized AS username,
                COALESCE(profile.display_name, (
                    SELECT u.name FROM account_user_links l
                    JOIN "User" u ON u.id = l.user_profile_id
                    WHERE l.account_id = listed.account_id AND l.is_primary
                )) AS display_name
         FROM listed
         LEFT JOIN handles handle
             ON handle.account_id = listed.account_id AND handle.state = 'active'
         LEFT JOIN public_profiles profile
             ON profile.owner_id = listed.account_id AND profile.owner_kind = 'account'
         ORDER BY kind = 'unlinked', kind = 'rest', cost_usd DESC NULLS LAST, calls DESC,
                  listed.account_id"#,
    )
    .bind(period.from)
    .bind(period.until)
    .bind(BROWSER_TIME)
    .bind(listed);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(too_slow());
    };
    let items = rows.iter().map(item).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "from": period.from,
        "until": period.until,
        "read_at": Utc::now(),
        "items": items,
        // Running time of hosted computers is kept for about a day.
        "not_recorded": ["computer_time"],
        "source": ["ai_usage", "owner_profile_history"],
    }))
}

fn item(row: &PgRow) -> Result<Value, sqlx::Error> {
    Ok(json!({
        "kind": row.try_get::<String, _>("kind")?,
        "account_id": row.try_get::<Option<Uuid>, _>("account_id")?,
        "username": row.try_get::<Option<String>, _>("username")?,
        "display_name": row.try_get::<Option<String>, _>("display_name")?,
        "people": row.try_get::<i64, _>("people")?,
        "calls": row.try_get::<i64, _>("calls")?,
        "input_tokens": row.try_get::<i64, _>("input_tokens")?,
        "output_tokens": row.try_get::<i64, _>("output_tokens")?,
        // Null when no call of the row has a known price.
        "cost_usd": row.try_get::<Option<f64>, _>("cost_usd")?,
        "browser_usd": row.try_get::<f64, _>("browser_usd")?,
        "own_key_usd": row.try_get::<f64, _>("own_key_usd")?,
        "unpriced_calls": row.try_get::<i64, _>("unpriced_calls")?,
    }))
}
