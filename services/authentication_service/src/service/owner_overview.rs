//! The owner's front page: people, workspaces, usernames, activity, model use
//! and errors, each with its period, unit and source.
//!
//! Every block names the table it was read from. What the product does not
//! record (a workspace's creation date, failed model calls) is listed under
//! `not_recorded`, so the page can say so instead of showing a zero.

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

use super::{owner_change::ChangeError, owner_incidents, owner_probe};

mod bots;
mod people_spend;
#[cfg(test)]
mod test;

const DEFAULT_WINDOW_HOURS: i64 = 168;
const MAX_WINDOW_HOURS: i64 = 24 * 90;
/// Rows each "top" list carries; the page links to the full section.
const TOP_ROWS: i64 = 10;
/// The gateway refreshes an open client's mark hourly and writes it within
/// a minute, so anyone still connected was marked within this long.
pub(crate) const CONNECTED_WITHIN_MINUTES: i64 = 65;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverviewQuery {
    window_hours: Option<i64>,
}

/// Refuses a query that `read` can't answer.
pub(crate) fn check(query: &Value) -> Result<(), ChangeError> {
    if is_bots_spend(query) {
        return bots::Period::parse(query).map(|_| ());
    }
    if is_people_spend(query) {
        return people_spend::Period::parse(query).map(|_| ());
    }
    window_hours(query).map(|_| ())
}

fn is_people_spend(query: &Value) -> bool {
    query.get("view").and_then(Value::as_str) == Some(people_spend::VIEW)
}

/// Period the query asks for, in hours.
fn window_hours(query: &Value) -> Result<i64, ChangeError> {
    let query = OverviewQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let window_hours = query.window_hours.unwrap_or(DEFAULT_WINDOW_HOURS);
    if !(1..=MAX_WINDOW_HOURS).contains(&window_hours) {
        return Err(ChangeError::Invalid);
    }
    Ok(window_hours)
}

fn is_bots_spend(query: &Value) -> bool {
    query.get("view").and_then(Value::as_str) == Some(bots::VIEW)
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    if is_bots_spend(&query) {
        return bots::spend(conn, bots::Period::parse(&query)?).await;
    }
    if is_people_spend(&query) {
        return people_spend::read(conn, people_spend::Period::parse(&query)?).await;
    }
    let window_hours = window_hours(&query)?;
    let now = Utc::now();
    let since = now - Duration::hours(window_hours);
    Ok(json!({
        "window_hours": window_hours,
        "since": since,
        "generated_at": now,
        "people": people(conn, since, now).await?,
        "workspaces": workspaces(conn).await?,
        "usernames": usernames(conn).await?,
        "models": usage(conn, since, "model").await?,
        "features": usage(conn, since, "feature").await?,
        "incidents": owner_incidents::read(conn, since, TOP_ROWS).await?,
        "not_recorded": ["workspace_created_at", "failed_model_calls"],
    }))
}

/// Stands in for a block whose query ran out of time.
fn too_slow() -> Value {
    json!({"unknown": owner_probe::TOO_SLOW})
}

fn count(row: &PgRow, name: &str) -> Result<i64, ChangeError> {
    row.try_get(name).map_err(ChangeError::Database)
}

async fn people(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) AS total,
                COUNT(*) FILTER (WHERE a.status = 'active') AS active_accounts,
                COUNT(*) FILTER (WHERE a.status = 'pending') AS pending,
                COUNT(*) FILTER (WHERE a.status = 'suspended') AS suspended,
                COUNT(*) FILTER (WHERE a.status = 'closed') AS closed,
                COUNT(*) FILTER (WHERE a.created_at >= $1) AS created,
                COUNT(*) FILTER (WHERE seen.at >= $1) AS visited,
                COUNT(*) FILTER (WHERE seen.at >= $2) AS connected,
                COUNT(*) FILTER (WHERE seen.at IS NULL) AS never_seen,
                MAX(seen.at) AS last_seen_at
         FROM accounts a
         LEFT JOIN (
             SELECT l.account_id, MAX(s.seen_at) AS at FROM account_user_links l
             JOIN user_last_seen s ON s.user_id = l.user_profile_id
             GROUP BY l.account_id
         ) seen ON seen.account_id = a.id",
    )
    .bind(since)
    .bind(now - Duration::minutes(CONNECTED_WITHIN_MINUTES));
    let rows = owner_probe::fetch(conn, query).await?;
    let Some(row) = rows.as_deref().and_then(<[PgRow]>::first) else {
        return Ok(too_slow());
    };
    Ok(json!({
        "total": count(row, "total")?,
        "active_accounts": count(row, "active_accounts")?,
        "pending": count(row, "pending")?,
        "suspended": count(row, "suspended")?,
        "closed": count(row, "closed")?,
        "created": count(row, "created")?,
        "visited": count(row, "visited")?,
        "connected": count(row, "connected")?,
        "connected_within_minutes": CONNECTED_WITHIN_MINUTES,
        "never_seen": count(row, "never_seen")?,
        "last_seen_at": row
            .try_get::<Option<DateTime<Utc>>, _>("last_seen_at")
            .map_err(ChangeError::Database)?,
        "source": ["accounts", "user_last_seen"],
    }))
}

async fn workspaces(conn: &mut PgConnection) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) FILTER (WHERE archived_at IS NULL) AS active,
                COUNT(*) FILTER (WHERE archived_at IS NOT NULL) AS archived,
                (SELECT COUNT(*) FROM team_user m JOIN team t2 ON t2.id = m.team_id
                 WHERE t2.archived_at IS NULL) AS memberships,
                (SELECT COUNT(DISTINCT m.user_id) FROM team_user m JOIN team t2 ON t2.id = m.team_id
                 WHERE t2.archived_at IS NULL) AS people
         FROM team",
    );
    let rows = owner_probe::fetch(conn, query).await?;
    let Some(row) = rows.as_deref().and_then(<[PgRow]>::first) else {
        return Ok(too_slow());
    };
    let query = sqlx::query(
        "SELECT t.id, t.name, h.normalized AS username, COUNT(m.user_id) AS members
         FROM team t
         LEFT JOIN team_user m ON m.team_id = t.id
         LEFT JOIN handles h ON h.team_id = t.id AND h.state = 'active'
         WHERE t.archived_at IS NULL
         GROUP BY t.id, t.name, h.normalized
         ORDER BY members DESC, t.name, t.id LIMIT $1",
    )
    .bind(TOP_ROWS);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(too_slow());
    };
    let largest = rows
        .iter()
        .map(|row| {
            Ok(json!({
                "team_id": row.try_get::<Uuid, _>("id")?,
                "name": row.try_get::<String, _>("name")?,
                "username": row.try_get::<Option<String>, _>("username")?,
                "members": row.try_get::<i64, _>("members")?,
            }))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(ChangeError::Database)?;
    Ok(json!({
        "active": count(row, "active")?,
        "archived": count(row, "archived")?,
        "memberships": count(row, "memberships")?,
        "people": count(row, "people")?,
        "largest": largest,
        "source": ["team", "team_user"],
    }))
}

async fn usernames(conn: &mut PgConnection) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) FILTER (WHERE state = 'active' AND owner_kind = 'account') AS people,
                COUNT(*) FILTER (WHERE state = 'active' AND owner_kind = 'team') AS teams,
                COUNT(*) FILTER (WHERE state = 'reserved'
                    AND (expires_at IS NULL OR expires_at > now())) AS reserved,
                COUNT(*) FILTER (WHERE state = 'system_reserved') AS system_reserved,
                COUNT(*) FILTER (WHERE state = 'retired') AS retired
         FROM handles",
    );
    let rows = owner_probe::fetch(conn, query).await?;
    let Some(row) = rows.as_deref().and_then(<[PgRow]>::first) else {
        return Ok(too_slow());
    };
    Ok(json!({
        "people": count(row, "people")?,
        "teams": count(row, "teams")?,
        "reserved": count(row, "reserved")?,
        "system_reserved": count(row, "system_reserved")?,
        "retired": count(row, "retired")?,
        "source": ["handles"],
    }))
}

/// Answered model calls grouped by one fixed `ai_usage` column, with totals
/// over every row, not just the listed ones.
async fn usage(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    column: &'static str,
) -> Result<Value, ChangeError> {
    let sql = format!(
        "WITH grouped AS (
             SELECT {column} AS name, COUNT(*) AS calls, COUNT(DISTINCT user_id) AS people,
                    SUM(input_tokens)::bigint AS input_tokens,
                    SUM(output_tokens)::bigint AS output_tokens,
                    SUM(total)::float8 AS cost_usd,
                    COUNT(*) FILTER (WHERE total IS NULL) AS unpriced_calls
             FROM ai_usage WHERE created_at >= $1 GROUP BY {column}
         )
         SELECT *, COUNT(*) OVER () AS group_count,
                (SUM(calls) OVER ())::bigint AS all_calls,
                (SUM(input_tokens) OVER ())::bigint AS all_input,
                (SUM(output_tokens) OVER ())::bigint AS all_output,
                SUM(cost_usd) OVER () AS all_cost,
                (SUM(unpriced_calls) OVER ())::bigint AS all_unpriced
         FROM grouped ORDER BY calls DESC, name LIMIT $2"
    );
    let query = sqlx::query(&sql).bind(since).bind(TOP_ROWS);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(too_slow());
    };
    let items = rows
        .iter()
        .map(|row| {
            Ok(json!({
                "name": row.try_get::<String, _>("name")?,
                "calls": row.try_get::<i64, _>("calls")?,
                "people": row.try_get::<i64, _>("people")?,
                "input_tokens": row.try_get::<i64, _>("input_tokens")?,
                "output_tokens": row.try_get::<i64, _>("output_tokens")?,
                "cost_usd": row.try_get::<Option<f64>, _>("cost_usd")?,
                "unpriced_calls": row.try_get::<i64, _>("unpriced_calls")?,
            }))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(ChangeError::Database)?;
    let total = |name| match rows.first() {
        Some(row) => row.try_get::<i64, _>(name).map_err(ChangeError::Database),
        None => Ok(0),
    };
    let cost: Option<f64> = match rows.first() {
        Some(row) => row.try_get("all_cost").map_err(ChangeError::Database)?,
        None => None,
    };
    Ok(json!({
        "items": items,
        "groups": total("group_count")?,
        "calls": total("all_calls")?,
        "input_tokens": total("all_input")?,
        "output_tokens": total("all_output")?,
        "cost_usd": cost,
        "unpriced_calls": total("all_unpriced")?,
        "source": ["ai_usage"],
    }))
}
