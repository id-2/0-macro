//! What the owner sees about a person beyond the account row: when they
//! registered, when they were last here, how they sign in and from what.

use chrono::{DateTime, Duration, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, Row, postgres::PgRow};
use uuid::Uuid;

use super::super::{owner_overview::CONNECTED_WITHIN_MINUTES, owner_probe};
use super::ChangeError;

const DEFAULT_WINDOW_HOURS: i64 = 24 * 30;
const MAX_WINDOW_HOURS: i64 = 24 * 90;

/// Adds `registered_at`, `last_seen_at`, `connected` and `workspaces` to each
/// account row of a page.
///
/// An account can be younger than its person: accounts were introduced later
/// and backfilled, so the registration date is the earliest one on record.
pub(super) async fn describe(
    conn: &mut PgConnection,
    items: &mut [Value],
) -> Result<(), ChangeError> {
    let ids: Vec<Uuid> = items.iter().filter_map(account_id).collect();
    let query = sqlx::query(
        r#"SELECT a.id,
                  LEAST(a.created_at, (
                      SELECT MIN(u."createdAt") FROM account_user_links l
                      JOIN "User" u ON u.id = l.user_profile_id
                      WHERE l.account_id = a.id AND NOT u."isAgent")) AS registered_at,
                  (SELECT MAX(s.seen_at) FROM account_user_links l
                   JOIN user_last_seen s ON s.user_id = l.user_profile_id
                   WHERE l.account_id = a.id) AS last_seen_at,
                  COALESCE((
                      SELECT jsonb_agg(jsonb_build_object('team_id', t.id, 'name', t.name,
                          'role', m.team_role, 'archived', t.archived_at IS NOT NULL)
                          ORDER BY t.name, t.id)
                      FROM account_user_links l
                      JOIN team_user m ON m.user_id = l.user_profile_id
                      JOIN team t ON t.id = m.team_id
                      WHERE l.account_id = a.id), '[]'::jsonb) AS workspaces
           FROM accounts a WHERE a.id = ANY($1)"#,
    )
    .bind(ids);
    // Without these facts the page still shows the account rows.
    let Some(rows) = owner_probe::fetch(conn, query).await? else {
        return Ok(());
    };
    let connected_since = Utc::now() - Duration::minutes(CONNECTED_WITHIN_MINUTES);
    for row in &rows {
        let id: Uuid = row.try_get("id")?;
        let Some(item) = items.iter_mut().find(|item| account_id(item) == Some(id)) else {
            continue;
        };
        let last_seen_at: Option<DateTime<Utc>> = row.try_get("last_seen_at")?;
        item["registered_at"] = json!(row.try_get::<Option<DateTime<Utc>>, _>("registered_at")?);
        item["last_seen_at"] = json!(last_seen_at);
        item["connected"] = json!(last_seen_at.is_some_and(|at| at >= connected_since));
        item["workspaces"] = row.try_get("workspaces")?;
    }
    Ok(())
}

fn account_id(item: &Value) -> Option<Uuid> {
    item.get("account_id")?.as_str()?.parse().ok()
}

/// Names for account ids, so a page can show a person instead of an id.
pub(crate) async fn names(conn: &mut PgConnection, ids: &[Uuid]) -> Result<Value, ChangeError> {
    let rows = sqlx::query(
        r#"SELECT a.id, h.normalized AS username, COALESCE(p.display_name, (
                  SELECT u.name FROM account_user_links l
                  JOIN "User" u ON u.id = l.user_profile_id
                  WHERE l.account_id = a.id AND l.is_primary)) AS display_name
           FROM accounts a
           LEFT JOIN handles h ON h.account_id = a.id AND h.state = 'active'
           LEFT JOIN public_profiles p ON p.owner_id = a.id AND p.owner_kind = 'account'
           WHERE a.id = ANY($1)"#,
    )
    .bind(ids)
    .fetch_all(conn)
    .await?;
    let mut names = Map::new();
    for row in &rows {
        names.insert(
            row.try_get::<Uuid, _>("id")?.to_string(),
            json!({
                "username": row.try_get::<Option<String>, _>("username")?,
                "display_name": row.try_get::<Option<String>, _>("display_name")?,
            }),
        );
    }
    Ok(Value::Object(names))
}

/// Sign-ins and devices of one account over the window.
///
/// A device token, an endpoint or a key id never leaves this function: the
/// page needs only what kind of device it is and when it was used.
pub(super) async fn activity(
    conn: &mut PgConnection,
    account_id: Uuid,
    window_hours: Option<i64>,
) -> Result<Value, ChangeError> {
    let window_hours = window_hours.unwrap_or(DEFAULT_WINDOW_HOURS);
    if !(1..=MAX_WINDOW_HOURS).contains(&window_hours) {
        return Err(ChangeError::Invalid);
    }
    let since = Utc::now() - Duration::hours(window_hours);
    Ok(json!({
        "account_id": account_id,
        "window_hours": window_hours,
        "since": since,
        "signins": signins(conn, account_id, since).await?,
        "devices": devices(conn, account_id).await?,
        "passkeys": passkeys(conn, account_id).await?,
        // Sign-in keeps no browser or desktop app name.
        "not_recorded": ["web_client", "desktop_client"],
    }))
}

fn too_slow() -> Value {
    json!({"unknown": owner_probe::TOO_SLOW})
}

async fn signins(
    conn: &mut PgConnection,
    account_id: Uuid,
    since: DateTime<Utc>,
) -> Result<Value, ChangeError> {
    let query = sqlx::query(
        "SELECT COUNT(*) FILTER (WHERE kind = 'signin.success') AS count,
                COUNT(*) FILTER (WHERE kind = 'signin.refused') AS refused,
                (SELECT occurred_at FROM owner_reporting_events
                 WHERE account_id = $1 AND kind = 'signin.success' AND erased_at IS NULL
                 ORDER BY occurred_at DESC LIMIT 1) AS last_at,
                (SELECT MIN(occurred_at) FROM owner_reporting_events
                 WHERE kind = 'signin.success') AS recorded_since
         FROM owner_reporting_events
         WHERE account_id = $1 AND kind IN ('signin.success', 'signin.refused')
           AND occurred_at >= $2 AND erased_at IS NULL",
    )
    .bind(account_id)
    .bind(since);
    let rows = owner_probe::fetch(conn, query).await?;
    let Some(row) = rows.as_deref().and_then(<[PgRow]>::first) else {
        return Ok(too_slow());
    };
    let recorded_since: Option<DateTime<Utc>> = row.try_get("recorded_since")?;
    if recorded_since.is_none() {
        return Ok(json!({"unknown": "not_recorded"}));
    }
    Ok(json!({
        "count": row.try_get::<i64, _>("count")?,
        "refused": row.try_get::<i64, _>("refused")?,
        "last_at": row.try_get::<Option<DateTime<Utc>>, _>("last_at")?,
        // A journal younger than the window undercounts it; the page says so.
        "recorded_since": recorded_since,
    }))
}

/// Phones registered for notifications. A browser never registers here, so an
/// empty list means "no phone app with notifications", not "no devices".
async fn devices(conn: &mut PgConnection, account_id: Uuid) -> Result<Value, ChangeError> {
    let query = sqlx::query_scalar::<_, Value>(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object('kind', kind, 'count', devices,
                    'registered_at', registered_at, 'last_used_at', last_used_at)
                    ORDER BY last_used_at DESC, kind), '[]'::jsonb)
         FROM (SELECT CASE d.device_type::text WHEN 'iosvoip' THEN 'ios_calls'
                           ELSE d.device_type::text END AS kind,
                      COUNT(*) AS devices, MIN(d.created_at) AT TIME ZONE 'UTC' AS registered_at,
                      MAX(d.last_used_at) AT TIME ZONE 'UTC' AS last_used_at
               FROM account_user_links l
               JOIN notification_user_device_registration d ON d.user_id = l.user_profile_id
               WHERE l.account_id = $1 GROUP BY 1) grouped",
    )
    .bind(account_id);
    Ok(query.fetch_one(conn).await?)
}

async fn passkeys(conn: &mut PgConnection, account_id: Uuid) -> Result<Value, ChangeError> {
    let row = sqlx::query(
        "SELECT COUNT(*) AS count, MAX(last_used_at) AS last_used_at
         FROM webauthn_credentials WHERE account_id = $1 AND revoked_at IS NULL",
    )
    .bind(account_id)
    .fetch_one(conn)
    .await?;
    Ok(json!({
        "count": row.try_get::<i64, _>("count")?,
        "last_used_at": row.try_get::<Option<DateTime<Utc>>, _>("last_used_at")?,
    }))
}
