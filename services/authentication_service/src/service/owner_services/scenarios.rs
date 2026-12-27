//! What each service actually did for people: one probe per user-visible
//! scenario (receiving IMAP mail, sending mail, syncing a calendar).
//!
//! A probe reads rows the product itself writes, so "available" always means
//! work succeeded inside the window. The rules that keep the map honest:
//! - a metric the source does not record is `null` ("not measured"), never 0;
//! - a readable source without activity is `idle`, not available and not down;
//! - a missing table, or a scenario nothing records, is `unknown`, not down.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row, postgres::PgRow};

use super::{ChangeError, owner_probe, table_present};

/// One user-visible scenario. `sql` takes the window start as `$1`, returns
/// exactly one row, and names only the columns its source can answer:
/// `operations`, `errors`, `refused`, `unconfirmed`, `pending`, `subjects`
/// (bigint), `p50_ms`, `p95_ms` (bigint), `oldest_pending_at`, `last_ok_at`,
/// `last_error_at` (timestamptz).
pub(super) struct Scenario {
    pub(super) service: &'static str,
    pub(super) id: &'static str,
    /// What one operation is, so a count never appears without its unit.
    unit: &'static str,
    /// Tables the probe reads; the first one names the source.
    tables: &'static [&'static str],
    sql: &'static str,
}

/// Scenarios people use that leave no readable trace in this database.
const UNOBSERVED: &[(&str, &str, &str)] = &[
    ("search", "search.queries", "not_recorded"),
    ("search", "search.indexing", "outside_database"),
    ("gateway", "gateway.requests", "outside_database"),
    ("infra", "infra.hosts", "outside_database"),
];

pub(super) const SCENARIOS: &[Scenario] = &[
    Scenario {
        service: "auth",
        id: "auth.signin",
        unit: "signins",
        tables: &["owner_reporting_events"],
        // A wrong code is the person's mistake; only an unreachable identity
        // provider is ours.
        sql: "SELECT COUNT(*) FILTER (WHERE kind = 'signin.success') AS operations,
                COUNT(*) FILTER (WHERE kind = 'signin.refused'
                    AND properties->>'reason' = 'upstream_unavailable') AS errors,
                COUNT(*) FILTER (WHERE kind = 'signin.refused'
                    AND properties->>'reason' IS DISTINCT FROM 'upstream_unavailable') AS refused,
                COUNT(DISTINCT account_id) FILTER (WHERE kind = 'signin.success') AS subjects,
                MAX(occurred_at) FILTER (WHERE kind = 'signin.success') AS last_ok_at,
                MAX(occurred_at) FILTER (WHERE kind = 'signin.refused'
                    AND properties->>'reason' = 'upstream_unavailable') AS last_error_at
              FROM owner_reporting_events
              WHERE occurred_at >= $1 AND erased_at IS NULL
                AND kind IN ('signin.success', 'signin.refused')",
    },
    Scenario {
        service: "auth",
        id: "auth.app_open",
        unit: "people",
        tables: &["user_last_seen"],
        sql: "SELECT COUNT(*) AS operations, COUNT(*) AS subjects, MAX(seen_at) AS last_ok_at
              FROM user_last_seen WHERE seen_at >= $1",
    },
    Scenario {
        service: "teams",
        id: "teams.invites",
        unit: "invites",
        tables: &["team_invite"],
        sql: "SELECT COUNT(*) AS operations, MAX(created_at) AS last_ok_at
              FROM team_invite WHERE created_at >= $1",
    },
    Scenario {
        service: "mail",
        id: "mail.receive_imap",
        unit: "sync_rounds",
        tables: &["email_sync_streams", "email_links"],
        sql: RECEIVE_IMAP,
    },
    Scenario {
        service: "mail",
        id: "mail.receive_gmail",
        unit: "sync_rounds",
        tables: &["email_sync_streams", "email_links"],
        sql: RECEIVE_GMAIL,
    },
    Scenario {
        service: "mail",
        id: "mail.receive_outlook",
        unit: "sync_rounds",
        tables: &["email_sync_streams", "email_links"],
        sql: RECEIVE_OUTLOOK,
    },
    Scenario {
        service: "mail",
        id: "mail.receive_rox",
        unit: "messages",
        tables: &["rox_inbound_deliveries"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT mailbox_account_id) AS subjects,
                MAX(received_at) AS last_ok_at
              FROM rox_inbound_deliveries WHERE received_at >= $1",
    },
    Scenario {
        service: "mail",
        id: "mail.send",
        unit: "messages",
        tables: &["email_send_attempts", "email_scheduled_messages"],
        // An unconfirmed send has an unknown outcome: it is neither a success
        // nor an error.
        sql: "SELECT COUNT(*) FILTER (WHERE a.sent) AS operations,
                COUNT(*) FILTER (WHERE NOT a.sent AND s.delivery_status = 'failed') AS errors,
                COUNT(*) FILTER (WHERE NOT a.sent AND (a.delivery_unconfirmed
                    OR s.delivery_status = 'unconfirmed')) AS unconfirmed,
                COUNT(*) FILTER (WHERE NOT a.sent AND NOT a.delivery_unconfirmed
                    AND COALESCE(s.delivery_status, 'ready') = 'ready'
                    AND COALESCE(a.send_time, a.created_at) <= now()) AS pending,
                MIN(COALESCE(a.send_time, a.created_at)) FILTER (WHERE NOT a.sent
                    AND NOT a.delivery_unconfirmed
                    AND COALESCE(s.delivery_status, 'ready') = 'ready'
                    AND COALESCE(a.send_time, a.created_at) <= now()) AS oldest_pending_at,
                COUNT(DISTINCT a.user_id) AS subjects,
                MAX(COALESCE(a.send_time, a.created_at)) FILTER (WHERE a.sent) AS last_ok_at,
                MAX(s.updated_at) FILTER (WHERE s.delivery_status = 'failed') AS last_error_at
              FROM email_send_attempts a
              LEFT JOIN email_scheduled_messages s
                ON s.message_id = a.message_id AND s.link_id = a.link_id
              WHERE NOT a.cancelled AND COALESCE(a.send_time, a.created_at) >= $1",
    },
    Scenario {
        service: "mail",
        id: "mail.import",
        unit: "imports",
        tables: &["email_backfill_jobs"],
        sql: "SELECT COUNT(*) FILTER (WHERE status = 'Complete' AND updated_at >= $1) AS operations,
                COUNT(*) FILTER (WHERE status = 'Failed' AND updated_at >= $1) AS errors,
                COUNT(*) FILTER (WHERE status IN ('Init', 'InProgress')) AS pending,
                MIN(created_at) FILTER (WHERE status IN ('Init', 'InProgress')) AS oldest_pending_at,
                MAX(updated_at) FILTER (WHERE status = 'Complete') AS last_ok_at,
                MAX(updated_at) FILTER (WHERE status = 'Failed') AS last_error_at
              FROM email_backfill_jobs",
    },
    Scenario {
        service: "calendar",
        id: "calendar.sync",
        unit: "calendars_synced",
        tables: &["calendar_accounts"],
        sql: "SELECT COUNT(*) FILTER (WHERE last_synced_at >= $1) AS operations,
                COUNT(*) FILTER (WHERE sync_status IN ('error', 'reauth_required')) AS errors,
                COUNT(*) FILTER (WHERE sync_status IN ('pending', 'syncing')) AS pending,
                COUNT(DISTINCT owner_id) FILTER (WHERE sync_status <> 'disabled') AS subjects,
                MAX(last_synced_at) AS last_ok_at,
                MAX(updated_at) FILTER (WHERE sync_status IN ('error', 'reauth_required'))
                    AS last_error_at
              FROM calendar_accounts",
    },
    Scenario {
        service: "calendar",
        id: "calendar.events",
        unit: "events_changed",
        tables: &["calendar_events"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT owner_id) AS subjects,
                MAX(updated_at) AS last_ok_at
              FROM calendar_events WHERE updated_at >= $1",
    },
    Scenario {
        service: "calendar",
        id: "calendar.reminders",
        unit: "reminders",
        tables: &["calendar_event_reminder_deliveries"],
        sql: "SELECT COUNT(*) FILTER (WHERE sent_at IS NOT NULL) AS operations,
                COUNT(*) FILTER (WHERE sent_at IS NULL AND fire_at <= now()) AS pending,
                MIN(fire_at) FILTER (WHERE sent_at IS NULL AND fire_at <= now())
                    AS oldest_pending_at,
                MAX(sent_at) AS last_ok_at
              FROM calendar_event_reminder_deliveries WHERE fire_at >= $1",
    },
    Scenario {
        service: "tasks",
        id: "tasks.created",
        unit: "tasks",
        tables: &["team_task"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT team_id) AS workspaces,
                MAX(created_at) AS last_ok_at
              FROM team_task WHERE created_at >= $1",
    },
    Scenario {
        service: "tasks",
        id: "tasks.reminders",
        unit: "reminders",
        tables: &["reminder_occurrence"],
        sql: "SELECT COUNT(*) FILTER (WHERE sent_at IS NOT NULL) AS operations,
                COUNT(*) FILTER (WHERE sent_at IS NULL AND scheduled_for <= now()) AS pending,
                MIN(scheduled_for) FILTER (WHERE sent_at IS NULL AND scheduled_for <= now())
                    AS oldest_pending_at,
                MAX(sent_at) AS last_ok_at
              FROM reminder_occurrence WHERE scheduled_for >= $1",
    },
    Scenario {
        service: "files",
        id: "files.documents",
        unit: "documents_changed",
        tables: &["\"Document\""],
        sql: "SELECT COUNT(*) FILTER (WHERE \"contentFailure\" IS NULL) AS operations,
                COUNT(*) FILTER (WHERE \"contentFailure\" IS NOT NULL) AS errors,
                COUNT(DISTINCT owner) AS subjects,
                MAX(\"updatedAt\") FILTER (WHERE \"contentFailure\" IS NULL)
                    AT TIME ZONE 'UTC' AS last_ok_at,
                MAX(\"updatedAt\") FILTER (WHERE \"contentFailure\" IS NOT NULL)
                    AT TIME ZONE 'UTC' AS last_error_at
              FROM \"Document\" WHERE \"updatedAt\" >= $1 AT TIME ZONE 'UTC'",
    },
    Scenario {
        service: "files",
        id: "files.uploads",
        unit: "uploads",
        tables: &["storage_reservations"],
        // An expired reservation is an upload nobody finished, not proof of an
        // outage, so it is counted apart from errors.
        sql: "SELECT COUNT(*) FILTER (WHERE state = 'committed') AS operations,
                COUNT(*) FILTER (WHERE state = 'expired') AS unconfirmed,
                COUNT(*) FILTER (WHERE state = 'reserved') AS pending,
                MIN(created_at) FILTER (WHERE state = 'reserved') AS oldest_pending_at,
                MAX(updated_at) FILTER (WHERE state = 'committed') AS last_ok_at
              FROM storage_reservations WHERE updated_at >= $1",
    },
    Scenario {
        service: "passwords",
        id: "passwords.usage",
        unit: "actions",
        tables: &["password_activity"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT user_id) AS subjects,
                COUNT(DISTINCT team_id) AS workspaces, MAX(occurred_at) AS last_ok_at
              FROM password_activity WHERE occurred_at >= $1",
    },
    Scenario {
        service: "agents",
        id: "agents.model_calls",
        unit: "model_calls",
        tables: &["ai_usage"],
        // ai_usage is written after a paid answer, so failed calls are absent.
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT user_id) AS subjects,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY duration_ms)::bigint AS p50_ms,
                percentile_cont(0.95) WITHIN GROUP (ORDER BY duration_ms)::bigint AS p95_ms,
                MAX(created_at) AS last_ok_at
              FROM ai_usage WHERE created_at >= $1",
    },
    Scenario {
        service: "agents",
        id: "agents.sessions",
        unit: "sessions",
        tables: &["agent_session"],
        sql: "SELECT COUNT(*) FILTER (WHERE turn_state = 'idle') AS operations,
                COUNT(*) FILTER (WHERE turn_state = 'failed') AS errors,
                COUNT(*) FILTER (WHERE turn_state IN ('starting', 'running', 'stopping', 'blocked'))
                    AS pending,
                COUNT(DISTINCT owner_id) AS subjects,
                MAX(modified_at) FILTER (WHERE turn_state = 'idle') AS last_ok_at,
                MAX(modified_at) FILTER (WHERE turn_state = 'failed') AS last_error_at
              FROM agent_session WHERE modified_at >= $1 AND NOT for_warming",
    },
    Scenario {
        service: "agents",
        id: "agents.routines",
        unit: "runs",
        tables: &["scheduled_action_run"],
        sql: "SELECT COUNT(*) FILTER (WHERE status = 'completed') AS operations,
                COUNT(*) FILTER (WHERE status = 'failed') AS errors,
                COUNT(*) FILTER (WHERE status IN ('skipped', 'limit_reached', 'cancelled', 'expired'))
                    AS refused,
                COUNT(*) FILTER (WHERE status = 'running') AS pending,
                MIN(started_at) FILTER (WHERE status = 'running') AS oldest_pending_at,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY EXTRACT(EPOCH FROM
                    finished_at - started_at) * 1000) FILTER (WHERE status = 'completed')::bigint
                    AS p50_ms,
                percentile_cont(0.95) WITHIN GROUP (ORDER BY EXTRACT(EPOCH FROM
                    finished_at - started_at) * 1000) FILTER (WHERE status = 'completed')::bigint
                    AS p95_ms,
                MAX(finished_at) FILTER (WHERE status = 'completed') AS last_ok_at,
                MAX(finished_at) FILTER (WHERE status = 'failed') AS last_error_at
              FROM scheduled_action_run WHERE started_at >= $1 AND NOT dry_run",
    },
    Scenario {
        service: "api",
        id: "api.completions",
        unit: "model_calls",
        tables: &["ai_usage"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT user_id) AS subjects,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY duration_ms)::bigint AS p50_ms,
                percentile_cont(0.95) WITHIN GROUP (ORDER BY duration_ms)::bigint AS p95_ms,
                MAX(created_at) AS last_ok_at
              FROM ai_usage
              WHERE created_at >= $1 AND feature = 'dynamic_completions_api'",
    },
    Scenario {
        service: "api",
        id: "api.webhooks",
        unit: "deliveries",
        tables: &["webhook_delivery", "webhook_delivery_attempt"],
        sql: "SELECT COUNT(*) FILTER (WHERE d.status = 'delivered') AS operations,
                COUNT(*) FILTER (WHERE d.status IN ('permanently_failed', 'exhausted')) AS errors,
                COUNT(*) FILTER (WHERE d.status IN ('queued', 'in_progress', 'retry_scheduled'))
                    AS pending,
                MIN(d.created_at) FILTER (WHERE d.status IN
                    ('queued', 'in_progress', 'retry_scheduled')) AS oldest_pending_at,
                (SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY duration_ms)
                 FROM webhook_delivery_attempt WHERE started_at >= $1)::bigint AS p50_ms,
                (SELECT percentile_cont(0.95) WITHIN GROUP (ORDER BY duration_ms)
                 FROM webhook_delivery_attempt WHERE started_at >= $1)::bigint AS p95_ms,
                MAX(d.delivered_at) AS last_ok_at,
                MAX(d.last_attempt_at) FILTER (WHERE d.status IN
                    ('permanently_failed', 'exhausted')) AS last_error_at
              FROM webhook_delivery d WHERE d.created_at >= $1",
    },
    Scenario {
        service: "calls",
        id: "calls.finished",
        unit: "calls",
        tables: &["call_records"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT created_by) AS subjects,
                MAX(ended_at) AS last_ok_at
              FROM call_records WHERE started_at >= $1",
    },
    Scenario {
        service: "calls",
        id: "calls.active",
        unit: "calls",
        tables: &["calls"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT created_by) AS subjects,
                MAX(created_at) AS last_ok_at
              FROM calls WHERE created_at >= $1",
    },
    Scenario {
        service: "comms",
        id: "comms.messages",
        unit: "messages",
        tables: &["comms_messages"],
        sql: "SELECT COUNT(*) AS operations, COUNT(DISTINCT sender_id) AS subjects,
                MAX(created_at) AS last_ok_at
              FROM comms_messages WHERE created_at >= $1 AND deleted_at IS NULL",
    },
    Scenario {
        service: "comms",
        id: "comms.push",
        unit: "pushes",
        tables: &["notification_message_receipt"],
        sql: "SELECT COUNT(*) FILTER (WHERE NOT failed) AS operations,
                COUNT(*) FILTER (WHERE failed) AS errors,
                COUNT(DISTINCT user_id) AS subjects,
                MAX(created_at) FILTER (WHERE NOT failed) AT TIME ZONE 'UTC' AS last_ok_at,
                MAX(failed_at) AT TIME ZONE 'UTC' AS last_error_at
              FROM notification_message_receipt WHERE created_at >= $1 AT TIME ZONE 'UTC'",
    },
    Scenario {
        service: "comms",
        id: "comms.whatsapp",
        unit: "messages",
        tables: &["whatsapp_send"],
        sql: "SELECT COUNT(*) FILTER (WHERE state = 'accepted') AS operations,
                COUNT(*) FILTER (WHERE state = 'failed') AS errors,
                COUNT(*) FILTER (WHERE state = 'unknown') AS unconfirmed,
                COUNT(*) FILTER (WHERE state IN ('pending', 'sending')) AS pending,
                MIN(created_at) FILTER (WHERE state IN ('pending', 'sending')) AS oldest_pending_at,
                COUNT(DISTINCT user_id) AS subjects,
                MAX(updated_at) FILTER (WHERE state = 'accepted') AS last_ok_at,
                MAX(updated_at) FILTER (WHERE state = 'failed') AS last_error_at
              FROM whatsapp_send WHERE created_at >= $1",
    },
    Scenario {
        service: "gateway",
        id: "gateway.sources",
        unit: "sources",
        tables: &["owner_upstream_sources"],
        sql: "SELECT COUNT(*) FILTER (WHERE status = 'healthy') AS operations,
                COUNT(*) FILTER (WHERE status IN
                    ('degraded', 'cooldown', 'exhausted', 'auth_expired')) AS errors,
                COUNT(*) FILTER (WHERE status = 'paused') AS refused,
                MAX(updated_at) FILTER (WHERE status = 'healthy' AND $1::timestamptz IS NOT NULL)
                    AS last_ok_at
              FROM owner_upstream_sources",
    },
    Scenario {
        service: "integrations",
        id: "integrations.imports",
        unit: "imports",
        tables: &["import_run"],
        sql: "SELECT COUNT(*) FILTER (WHERE status = 'completed') AS operations,
                COUNT(*) FILTER (WHERE status = 'failed') AS errors,
                COUNT(*) FILTER (WHERE status IN ('running', 'importing')) AS pending,
                COUNT(DISTINCT user_id) AS subjects,
                MAX(updated_at) FILTER (WHERE status = 'completed') AS last_ok_at,
                MAX(updated_at) FILTER (WHERE status = 'failed') AS last_error_at
              FROM import_run WHERE updated_at >= $1",
    },
    Scenario {
        service: "integrations",
        id: "integrations.plugins",
        unit: "plugin_changes",
        tables: &["extension_operations"],
        sql: "SELECT COUNT(*) FILTER (WHERE phase = 'committed') AS operations,
                COUNT(*) FILTER (WHERE phase = 'restore_failed') AS errors,
                COUNT(*) FILTER (WHERE phase IN ('refused', 'cancelled', 'restored')) AS refused,
                COUNT(*) FILTER (WHERE phase = 'confirmed') AS pending,
                COUNT(DISTINCT user_id) AS subjects,
                MAX(settled_at) FILTER (WHERE phase = 'committed') AS last_ok_at,
                MAX(settled_at) FILTER (WHERE phase = 'restore_failed') AS last_error_at
              FROM extension_operations WHERE created_at >= $1",
    },
];

// `last_sync_error_at` is cleared by the next good sync, so a set value is an
// error that is still open. It counts even when it began before the window.
macro_rules! receive_sql {
    ($provider:literal) => {
        concat!(
            "SELECT s.operations, s.last_ok_at, s.parked AS pending,
                l.errors, l.subjects, l.last_error_at
             FROM (SELECT COUNT(*) FILTER (WHERE last_completed_at >= $1) AS operations,
                     MAX(last_completed_at) AS last_ok_at,
                     COUNT(*) FILTER (WHERE parked_at IS NOT NULL) AS parked
                   FROM email_sync_streams
                   WHERE provider = '",
            $provider,
            "' AND kind NOT IN ('contacts', 'contacts_catalog', 'contacts_profile', 'calendar')) s,
                  (SELECT COUNT(*) FILTER (WHERE needs_reauth OR last_sync_error_at IS NOT NULL)
                       AS errors,
                     COUNT(*) AS subjects, MAX(last_sync_error_at) AS last_error_at
                   FROM email_links WHERE provider = '",
            $provider,
            "' AND is_sync_active) l"
        )
    };
}
const RECEIVE_IMAP: &str = receive_sql!("IMAP");
const RECEIVE_GMAIL: &str = receive_sql!("GMAIL");
const RECEIVE_OUTLOOK: &str = receive_sql!("OUTLOOK");

/// The one word the owner sees. Errors only make a scenario `failing` when
/// nothing succeeded beside them.
fn state(operations: Option<i64>, errors: Option<i64>) -> &'static str {
    match (operations, errors.unwrap_or(0)) {
        (None, _) => "unknown",
        (Some(0), 0) => "idle",
        (Some(0), _) => "failing",
        (Some(_), 0) => "available",
        (Some(_), _) => "degraded",
    }
}

/// A column the scenario's source cannot answer is absent from its SQL.
fn metric<'r, T>(row: &'r PgRow, name: &str) -> Result<Option<T>, ChangeError>
where
    T: sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    match row.try_get::<Option<T>, _>(name) {
        Ok(value) => Ok(value),
        Err(sqlx::Error::ColumnNotFound(_)) => Ok(None),
        Err(error) => Err(ChangeError::Database(error)),
    }
}

/// Probe every scenario of `service`, observed ones first.
pub(super) async fn read(
    conn: &mut PgConnection,
    service: &str,
    since: DateTime<Utc>,
) -> Result<Vec<Value>, ChangeError> {
    let mut scenarios = Vec::new();
    for scenario in SCENARIOS.iter().filter(|item| item.service == service) {
        scenarios.push(probe(conn, scenario, since).await?);
    }
    scenarios.extend(
        UNOBSERVED
            .iter()
            .filter(|(owner, ..)| *owner == service)
            .map(|(_, id, reason)| json!({"id": id, "state": "unknown", "reason": reason})),
    );
    Ok(scenarios)
}

async fn probe(
    conn: &mut PgConnection,
    scenario: &Scenario,
    since: DateTime<Utc>,
) -> Result<Value, ChangeError> {
    let source = scenario.tables.first().map(|name| name.trim_matches('"'));
    for table in scenario.tables {
        if !table_present(conn, table).await? {
            return Ok(json!({
                "id": scenario.id,
                "state": "unknown",
                "reason": "source_missing",
                "source": source,
            }));
        }
    }
    let rows = owner_probe::fetch(conn, sqlx::query(scenario.sql).bind(since)).await?;
    let Some(row) = rows.as_deref().and_then(<[PgRow]>::first) else {
        return Ok(json!({
            "id": scenario.id,
            "state": "unknown",
            "reason": owner_probe::TOO_SLOW,
            "source": source,
        }));
    };
    let operations = metric::<i64>(row, "operations")?;
    let errors = metric::<i64>(row, "errors")?;
    Ok(json!({
        "id": scenario.id,
        "state": state(operations, errors),
        "source": source,
        "unit": scenario.unit,
        "operations": operations,
        "errors": errors,
        "refused": metric::<i64>(row, "refused")?,
        "unconfirmed": metric::<i64>(row, "unconfirmed")?,
        "pending": metric::<i64>(row, "pending")?,
        "people": metric::<i64>(row, "subjects")?,
        "workspaces": metric::<i64>(row, "workspaces")?,
        "p50_ms": metric::<i64>(row, "p50_ms")?,
        "p95_ms": metric::<i64>(row, "p95_ms")?,
        "oldest_pending_at": metric::<DateTime<Utc>>(row, "oldest_pending_at")?,
        "last_ok_at": metric::<DateTime<Utc>>(row, "last_ok_at")?,
        "last_error_at": metric::<DateTime<Utc>>(row, "last_error_at")?,
    }))
}

#[cfg(test)]
mod test;
