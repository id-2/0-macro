//! Errors people ran into, by person, workspace and place.
//!
//! Only closed codes leave this module: provider messages and `last_error`
//! texts can quote mail, addresses or tokens, so they are never selected.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::{owner_change::ChangeError, owner_probe};

#[cfg(test)]
mod test;

/// Places that record who hit an error. Services outside this list may still
/// fail; the console says so instead of reading silence as health.
pub(crate) const COVERED_PLACES: &[&str] = &[
    "auth.signin",
    "mail.receive",
    "mail.send",
    "calendar.sync",
    "files.documents",
    "agents.sessions",
    "agents.routines",
    "api.webhooks",
    "comms.whatsapp",
    "integrations.imports",
    "integrations.plugins",
];

/// Error groups since `since`, most recent first.
pub(crate) async fn read(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    limit: i64,
) -> Result<Value, ChangeError> {
    // One extra row tells a full list from a cut one.
    let query = sqlx::query(include_str!("owner_incidents/incidents.sql"))
        .bind(since)
        .bind(limit + 1);
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(json!({"unknown": owner_probe::TOO_SLOW}));
    };
    let truncated = i64::try_from(rows.len()).is_ok_and(|len| len > limit);
    let items = rows
        .iter()
        .take(usize::try_from(limit).unwrap_or(0))
        .map(|row| {
            Ok(json!({
                "place": row.try_get::<String, _>("place")?,
                "code": row.try_get::<Option<String>, _>("code")?,
                "account_id": row.try_get::<Option<Uuid>, _>("account_id")?,
                "username": row.try_get::<Option<String>, _>("username")?,
                "team_id": row.try_get::<Option<Uuid>, _>("team_id")?,
                "team_name": row.try_get::<Option<String>, _>("team_name")?,
                "errors": row.try_get::<i64, _>("errors")?,
                "last_at": row.try_get::<DateTime<Utc>, _>("last_at")?,
            }))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()
        .map_err(ChangeError::Database)?;
    Ok(json!({
        "items": items,
        "truncated": truncated,
        "covered_places": COVERED_PLACES,
    }))
}
