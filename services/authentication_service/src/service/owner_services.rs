//! Platform-owner service control map (PR8/U10; R61-R64, R67).
//!
//! Each row is derived from real sources reachable from this database:
//! sign-in facts and source health from `owner_reporting_*`, workspace and
//! outbox rows for teams, `storage_*` quota rows for files, backfill jobs for
//! mail, notification rows for comms, per-operation query facts for agents,
//! and the shared `domain_outbox` for integrations. Calendar, search and the
//! model gateway have no readable source in this boundary and are reported
//! as observation-only with an explicit reason instead of fabricated numbers.
//!
//! A missing queue table is reported as `missing`, a present table without a
//! usable timestamp as `unknown`: neither ever renders as zero lag. Only one
//! command has a real local executor here
//! (`team_storage.set_member_contribution_cap`, backed by
//! `user_quota::storage_quota`); every other row refuses execution with the
//! reason why. Supported commands run through the same preview/execute owner
//! boundary as every other domain, so confirmation, owner auth and the audit
//! record come from `api::owner`, not from this module.

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use user_quota::storage_quota::{
    ContributorCapacityInput, StorageQuotaError, TEAM_BASE_QUOTA_BYTES,
    compute_team_allocation_plan, set_contribution_in_tx, team_summary_in_tx,
};
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};
use super::owner_reporting::SOURCE_STALE_AFTER;

#[cfg(test)]
pub(super) mod test;

/// Default observation window for the service map.
const DEFAULT_WINDOW_HOURS: i64 = 24;
/// Widest window the map accepts (7 days).
const MAX_WINDOW_HOURS: i64 = 168;
/// Freshness bar for the shared physical pool, mirroring the quota default.
const PHYSICAL_POOL_FRESH_SECS: i64 = 300;

/// Executor id of the only command this map can run locally.
pub const SET_CONTRIBUTION_CAP: &str = "team_storage.set_member_contribution_cap";

/// Read the service control map. `query` accepts an optional `service` id,
/// an optional `team_id` scope for the quota rows, and `window_hours`.
pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let query = MapQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let window_hours = query.window_hours.unwrap_or(DEFAULT_WINDOW_HOURS);
    if !(1..=MAX_WINDOW_HOURS).contains(&window_hours) {
        return Err(ChangeError::Invalid);
    }
    if let Some(service) = &query.service
        && !SERVICE_IDS.contains(&service.as_str())
    {
        return Err(ChangeError::Invalid);
    }
    if query.team_id.is_some_and(|id| id.is_nil()) {
        return Err(ChangeError::Invalid);
    }
    let since = Utc::now() - Duration::hours(window_hours);
    let mut gaps = Vec::new();
    let mut rows = Vec::new();
    for service in SERVICE_IDS {
        if let Some(filter) = &query.service
            && filter.as_str() != *service
        {
            continue;
        }
        rows.push(match *service {
            "auth" => auth_row(conn, since, &mut gaps).await?,
            "teams" => teams_row(conn, since, &mut gaps).await?,
            "files" => files_row(conn, since, query.team_id, &mut gaps).await?,
            "mail" => mail_row(conn, since, &mut gaps).await?,
            "calendar" => calendar_row(&mut gaps),
            "comms" => comms_row(conn, since, &mut gaps).await?,
            "agents" => agents_row(conn, since, &mut gaps).await?,
            "search" => search_row(&mut gaps),
            "integrations" => integrations_row(conn, since, &mut gaps).await?,
            "gateway" => gateway_row(&mut gaps),
            "infra" => infra_row(conn, &mut gaps).await?,
            _ => unreachable!("service filter is validated above"),
        });
    }
    Ok(json!({
        "rows": rows,
        "gaps": gaps,
        "window_hours": window_hours,
        "generated_at": Utc::now(),
    }))
}

const SERVICE_IDS: &[&str] = &[
    "auth",
    "teams",
    "files",
    "mail",
    "calendar",
    "comms",
    "agents",
    "search",
    "integrations",
    "gateway",
    "infra",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapQuery {
    service: Option<String>,
    team_id: Option<Uuid>,
    window_hours: Option<i64>,
}

// ---------------------------------------------------------------------------
// Small defensive probes: every metric degrades instead of failing.
// ---------------------------------------------------------------------------

async fn table_present(conn: &mut PgConnection, table: &str) -> Result<bool, ChangeError> {
    let present: bool = sqlx::query("SELECT to_regclass($1) IS NOT NULL")
        .bind(table)
        .fetch_one(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .try_get(0)
        .map_err(ChangeError::Database)?;
    Ok(present)
}

async fn column_present(
    conn: &mut PgConnection,
    table: &str,
    column: &str,
) -> Result<bool, ChangeError> {
    let present: bool = sqlx::query(
        "SELECT EXISTS(SELECT 1 FROM information_schema.columns
         WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2)",
    )
    .bind(table)
    .bind(column)
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?
    .try_get(0)
    .map_err(ChangeError::Database)?;
    Ok(present)
}

async fn count_rows(
    conn: &mut PgConnection,
    table: &str,
    predicate: &str,
    since: Option<DateTime<Utc>>,
) -> Result<Option<i64>, ChangeError> {
    if !table_present(conn, table).await? {
        return Ok(None);
    }
    let sql = format!("SELECT COALESCE(COUNT(*), 0)::bigint AS n FROM {table} WHERE {predicate}");
    // Predicates without a `$1` placeholder (e.g. `TRUE`) take no parameter:
    // sending one would fail against the extended protocol.
    let mut query = sqlx::query(&sql);
    if predicate.contains("$1") {
        query = query.bind(since);
    }
    let count: i64 = query
        .fetch_one(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .try_get("n")
        .map_err(ChangeError::Database)?;
    Ok(Some(count))
}

/// First usable timestamp column from `candidates`, if the table has one.
async fn timestamp_column<'a>(
    conn: &mut PgConnection,
    table: &str,
    candidates: &[&'a str],
) -> Result<Option<&'a str>, ChangeError> {
    for candidate in candidates {
        if column_present(conn, table, candidate).await? {
            return Ok(Some(*candidate));
        }
    }
    Ok(None)
}

/// Pending rows plus the age of the oldest one. `timestamp_candidates` are
/// probed in order; when none exists the age stays unknown instead of zero.
async fn pending_queue(
    conn: &mut PgConnection,
    table: &str,
    pending_predicate: &str,
    timestamp_candidates: &[&str],
) -> Result<Option<PendingQueue>, ChangeError> {
    if !table_present(conn, table).await? {
        return Ok(None);
    }
    let Some(column) = timestamp_column(conn, table, timestamp_candidates).await? else {
        let pending = count_rows(conn, table, pending_predicate, None)
            .await?
            .unwrap_or(0);
        return Ok(Some(PendingQueue {
            pending,
            oldest_age_secs: None,
        }));
    };
    let sql = format!(
        "SELECT COALESCE(COUNT(*), 0)::bigint AS pending,
                MAX(EXTRACT(EPOCH FROM (now() - {column})))::bigint AS oldest_age_secs
         FROM {table} WHERE {pending_predicate}"
    );
    let row = sqlx::query(&sql)
        .fetch_one(&mut *conn)
        .await
        .map_err(ChangeError::Database)?;
    Ok(Some(PendingQueue {
        pending: row.try_get("pending").map_err(ChangeError::Database)?,
        oldest_age_secs: row
            .try_get::<Option<i64>, _>("oldest_age_secs")
            .map_err(ChangeError::Database)?,
    }))
}

struct PendingQueue {
    pending: i64,
    oldest_age_secs: Option<i64>,
}

/// Render a queue signal. A missing table and a missing timestamp are
/// distinct states; neither renders as zero lag.
fn queue_state(queue: Option<PendingQueue>, not_applicable: Option<&str>) -> Value {
    if let Some(reason) = not_applicable {
        return json!({"state": "not_applicable", "reason": reason});
    }
    match queue {
        None => json!({"state": "missing", "reason": "no queue table in this database"}),
        Some(queue) if queue.pending == 0 => json!({
            "state": "empty",
            "pending": 0,
            "oldest_age_secs": null,
            "reason": "table present, no backlog; no lag signal, not zero lag",
        }),
        Some(queue) => {
            let mut state = json!({
                "state": if queue.oldest_age_secs.is_some() { "observed" } else { "unknown" },
                "pending": queue.pending,
                "oldest_age_secs": queue.oldest_age_secs,
            });
            if queue.oldest_age_secs.is_none() {
                state["reason"] =
                    json!("table present but no usable due timestamp; age unknown, not zero");
            }
            state
        }
    }
}

fn observed(state: &str, detail: impl Into<String>) -> Value {
    json!({"state": state, "detail": detail.into()})
}

fn observation_only(reason: impl Into<String>) -> Value {
    json!({"reason": reason.into()})
}

fn supported_command(
    id: &str,
    unit: &str,
    scope: &str,
    confirmation: &str,
    expected_effect: &str,
) -> Value {
    json!({
        "id": id,
        "executor": format!("local:{id}"),
        "unit": unit,
        "scope": scope,
        "confirmation": confirmation,
        "expected_effect": expected_effect,
    })
}

fn contribution_cap_command(scope: &str) -> Value {
    supported_command(
        SET_CONTRIBUTION_CAP,
        "bytes",
        scope,
        "owner passkey assertion on a signed preview plus explicit confirm:true in the command",
        "team ceiling is recomputed immediately; when usage exceeds the new ceiling \
         the team enters deficit mode: new team writes are rejected locally while reads, \
         exports, personal writes and other teams keep working, and no bytes are deleted. \
         Raising the cap back restores writes.",
    )
}

// ---------------------------------------------------------------------------
// Rows (R61). Each row aggregates one plan-table service.
// ---------------------------------------------------------------------------

async fn auth_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "owner_reporting_events").await? {
        gaps.push("auth: owner_reporting_events is missing".to_owned());
        return Ok(service_row(
            "auth",
            observed("unknown", "signin facts are missing"),
            json!({"state": "unknown", "detail": "no signin facts"}),
            None,
            None,
            queue_state(None, Some("signin is synchronous; no queue")),
            None,
            vec![limit(
                "signin attempt rate",
                "attempts",
                "short sliding window",
                "enforced in the auth service; not readable from this boundary",
            )],
            vec![],
            Some(observation_only(
                "session and credential commands run in the auth/session boundary, \
                 not from the services map",
            )),
        ));
    }
    let row = sqlx::query(
        "SELECT COUNT(*) FILTER (WHERE kind = 'signin.attempt')::bigint AS attempts,
                COUNT(*) FILTER (WHERE kind = 'signin.refused')::bigint AS refusals,
                COUNT(*) FILTER (WHERE kind = 'signin.success')::bigint AS successes,
                COUNT(DISTINCT account_id) FILTER (WHERE kind = 'signin.success')::bigint AS people,
                COUNT(*) FILTER (WHERE kind = 'session.end')::bigint AS session_ends
         FROM owner_reporting_events WHERE occurred_at >= $1 AND erased_at IS NULL",
    )
    .bind(since)
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let attempts: i64 = row.try_get("attempts").map_err(ChangeError::Database)?;
    let refusals: i64 = row.try_get("refusals").map_err(ChangeError::Database)?;
    let successes: i64 = row.try_get("successes").map_err(ChangeError::Database)?;
    let people: i64 = row.try_get("people").map_err(ChangeError::Database)?;
    let session_ends: i64 = row.try_get("session_ends").map_err(ChangeError::Database)?;

    let mut health = observed(
        "available",
        format!(
            "{attempts} attempts, {successes} successes, {session_ends} session ends in window"
        ),
    );
    if table_present(conn, "owner_reporting_source_health").await? {
        let cutoff = Utc::now() - SOURCE_STALE_AFTER;
        let stale: i64 = sqlx::query(
            "SELECT COALESCE(COUNT(*), 0)::bigint AS n FROM owner_reporting_source_health
             WHERE last_seen_at < $1",
        )
        .bind(cutoff)
        .fetch_one(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .try_get("n")
        .map_err(ChangeError::Database)?;
        if stale > 0 {
            health = observed(
                "degraded",
                format!(
                    "{stale} reporting source(s) stale; affected facts read as unknown, not zero"
                ),
            );
        }
    } else {
        gaps.push("auth: owner_reporting_source_health is missing".to_owned());
    }
    Ok(service_row(
        "auth",
        health,
        json!({"state": "full", "detail": "attempts, refusals, successes and session ends"}),
        Some(refusals),
        None,
        queue_state(None, Some("signin is synchronous; no queue")),
        Some(people),
        vec![limit(
            "signin attempt rate",
            "attempts",
            "short sliding window",
            "enforced in the auth service; not readable from this boundary",
        )],
        vec![],
        Some(observation_only(
            "signin facts carry no latency; session and credential commands run \
             in the auth/session boundary, not from the services map",
        )),
    ))
}

async fn teams_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "owner_workspace_state").await? {
        gaps.push("teams: owner_workspace_state is missing".to_owned());
        return Ok(service_row(
            "teams",
            observed("unknown", "workspace state is missing"),
            json!({"state": "unknown", "detail": "no workspace rows"}),
            None,
            None,
            queue_state(None, None),
            None,
            vec![],
            vec![contribution_cap_command(
                "one member's storage contribution in one team",
            )],
            None,
        ));
    }
    let row = sqlx::query(
        "SELECT COALESCE(COUNT(*), 0)::bigint AS teams,
                COUNT(*) FILTER (WHERE archived_at IS NOT NULL)::bigint AS archived,
                COUNT(*) FILTER (WHERE membership_conflict)::bigint AS conflicts
         FROM owner_workspace_state",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let teams: i64 = row.try_get("teams").map_err(ChangeError::Database)?;
    let archived: i64 = row.try_get("archived").map_err(ChangeError::Database)?;
    let conflicts: i64 = row.try_get("conflicts").map_err(ChangeError::Database)?;
    let seats = count_rows(conn, "team_user", "TRUE", None)
        .await?
        .unwrap_or(0);
    let invites = count_rows(conn, "team_invite", "created_at >= $1", Some(since))
        .await?
        .unwrap_or(0);
    let queue = pending_queue(
        conn,
        "owner_team_event_outbox",
        "available_at <= now() AND lease_id IS NULL",
        &["available_at"],
    )
    .await?;
    if !table_present(conn, "owner_team_event_outbox").await? {
        gaps.push("teams: owner_team_event_outbox is missing; backlog unknown".to_owned());
    }
    Ok(service_row(
        "teams",
        observed("available", format!("{teams} teams ({archived} archived)")),
        json!({"state": "full", "detail": "teams, seats, invites and outbox backlog"}),
        Some(conflicts),
        None,
        queue_state(queue, None),
        Some(seats),
        vec![
            limit(
                "team seats",
                "seats",
                "per team",
                "enforced by membership commands; lowering a quota never removes a seat",
            ),
            limit(
                "invites",
                "invites",
                "per team per day",
                "enforced by membership commands; not readable from this boundary",
            ),
        ],
        vec![contribution_cap_command(
            "one member's storage contribution in one team",
        )],
        None,
    ))
}

async fn files_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    team_id: Option<Uuid>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "storage_accounts").await? {
        gaps.push("files: storage_accounts is missing".to_owned());
        return Ok(service_row(
            "files",
            observed("unknown", "quota ledger is missing"),
            json!({"state": "unknown", "detail": "no quota rows"}),
            None,
            None,
            queue_state(None, None),
            None,
            vec![],
            vec![contribution_cap_command(
                "one member's storage contribution in one team",
            )],
            None,
        ));
    }
    let scope = match team_id {
        Some(id) => format!("owner_kind = 'team' AND owner_id = '{id}'"),
        None => "owner_kind = 'team'".to_owned(),
    };
    let row = sqlx::query(&format!(
        "SELECT COALESCE(COUNT(*), 0)::bigint AS teams,
                COALESCE(SUM(used_bytes), 0)::bigint AS used,
                COALESCE(SUM(reserved_bytes), 0)::bigint AS reserved,
                COUNT(*) FILTER (WHERE deficit_bytes > 0)::bigint AS deficit_teams,
                COALESCE(SUM(deficit_bytes), 0)::bigint AS deficit
         FROM storage_accounts WHERE {scope}"
    ))
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let used: i64 = row.try_get("used").map_err(ChangeError::Database)?;
    let reserved: i64 = row.try_get("reserved").map_err(ChangeError::Database)?;
    let deficit_teams: i64 = row
        .try_get("deficit_teams")
        .map_err(ChangeError::Database)?;
    let deficit: i64 = row.try_get("deficit").map_err(ChangeError::Database)?;
    let teams: i64 = row.try_get("teams").map_err(ChangeError::Database)?;

    let contributors = count_rows(conn, "team_storage_contributions", "TRUE", None)
        .await?
        .unwrap_or(0);
    let active_reservations = count_rows(conn, "storage_reservations", "state = 'reserved'", None)
        .await?
        .unwrap_or(0);
    let expired_24h = if column_present(conn, "storage_reservations", "updated_at").await? {
        count_rows(
            conn,
            "storage_reservations",
            "state = 'expired' AND updated_at >= $1",
            Some(since),
        )
        .await?
    } else {
        None
    };

    let mut health = observed(
        "available",
        format!("{teams} provisioned teams, {used} bytes used, {reserved} bytes reserved"),
    );
    if deficit_teams > 0 {
        health = observed(
            "degraded",
            format!(
                "{deficit_teams} team(s) in deficit ({deficit} bytes uncovered); \
                     new team writes are rejected locally, reads keep working"
            ),
        );
    }
    if table_present(conn, "physical_pool_state").await? {
        let pool: Option<(Option<i64>, Option<i64>, DateTime<Utc>)> = {
            let row = sqlx::query(
                "SELECT limit_bytes, usage_bytes, observed_at FROM physical_pool_state
                 WHERE pool_id = 'primary' LIMIT 1",
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(ChangeError::Database)?;
            row.map(|row| {
                Ok::<_, ChangeError>((
                    row.try_get::<Option<i64>, _>("limit_bytes")
                        .map_err(ChangeError::Database)?,
                    row.try_get::<Option<i64>, _>("usage_bytes")
                        .map_err(ChangeError::Database)?,
                    row.try_get::<DateTime<Utc>, _>("observed_at")
                        .map_err(ChangeError::Database)?,
                ))
            })
            .transpose()?
        };
        match pool {
            Some((limit, usage, observed_at)) => {
                let age = (Utc::now() - observed_at).num_seconds().max(0);
                if limit.is_none() || usage.is_none() || age > PHYSICAL_POOL_FRESH_SECS {
                    health = observed(
                        "degraded",
                        "physical pool telemetry is unknown or stale; strict writes pause, \
                         reads and deficit accounting keep working",
                    );
                }
            }
            None => gaps.push(
                "files: physical_pool_state has no 'primary' row; pool health unknown".to_owned(),
            ),
        }
    } else {
        gaps.push("files: physical_pool_state is missing; pool health unknown".to_owned());
    }
    Ok(service_row(
        "files",
        health,
        json!({"state": "full", "detail": "quota ledger, contributions, reservations and pool telemetry"}),
        expired_24h,
        None,
        queue_state(
            Some(PendingQueue {
                pending: active_reservations,
                oldest_age_secs: None,
            }),
            None,
        ),
        Some(contributors),
        vec![
            limit(
                "team base quota",
                "bytes",
                "per team",
                &format!("{TEAM_BASE_QUOTA_BYTES} bytes unless reprovisioned"),
            ),
            limit(
                "team ceiling",
                "bytes",
                "per team",
                "base plus effective member contributions; live value in the change preview",
            ),
            limit(
                "team growth in deficit",
                "bytes",
                "per team",
                "zero while deficit_bytes > 0; rejections delete nothing",
            ),
        ],
        vec![contribution_cap_command(
            "one member's storage contribution in one team",
        )],
        None,
    ))
}

async fn mail_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "email_backfill_jobs").await? {
        gaps.push("mail: email_backfill_jobs is missing".to_owned());
        return Ok(service_row(
            "mail",
            observed("unknown", "mail backlog source is missing"),
            json!({"state": "unknown", "detail": "no mail rows"}),
            None,
            None,
            queue_state(None, None),
            None,
            vec![],
            vec![],
            Some(observation_only(
                "outbound sends pause in the mail service; resending mail with an \
                 unknown outcome is forbidden",
            )),
        ));
    }
    let statuses: Vec<(String, i64)> = sqlx::query(
        "SELECT status::text AS status, COALESCE(COUNT(*), 0)::bigint AS n
         FROM email_backfill_jobs GROUP BY status::text ORDER BY n DESC",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?
    .iter()
    .map(|row| {
        Ok::<_, ChangeError>((
            row.try_get::<String, _>("status")
                .map_err(ChangeError::Database)?,
            row.try_get::<i64, _>("n").map_err(ChangeError::Database)?,
        ))
    })
    .collect::<Result<_, _>>()?;
    let pending: i64 = statuses
        .iter()
        .filter(|(status, _)| !["Complete", "Cancelled", "Failed"].contains(&status.as_str()))
        .map(|(_, n)| n)
        .sum();
    let failed_24h = match timestamp_column(
        conn,
        "email_backfill_jobs",
        &["updated_at", "created_at", "started_at"],
    )
    .await?
    {
        Some(column) => {
            count_rows(
                conn,
                "email_backfill_jobs",
                &format!("status::text = 'Failed' AND {column} >= $1"),
                Some(since),
            )
            .await?
        }
        None => None,
    };
    let queue = pending_queue(
        conn,
        "email_backfill_jobs",
        "status::text NOT IN ('Complete', 'Cancelled', 'Failed')",
        &["updated_at", "created_at", "started_at"],
    )
    .await?;
    Ok(service_row(
        "mail",
        observed("available", format!("{pending} backfill job(s) pending")),
        json!({"state": "partial", "detail": "backfill jobs by status; per-message delivery is not visible here"}),
        failed_24h,
        None,
        queue_state(queue, None),
        None,
        vec![limit(
            "outbound mail",
            "messages",
            "per mailbox per day",
            "enforced in the mail service; not readable from this boundary",
        )],
        vec![],
        Some(observation_only(
            "pausing outbound mail or imports runs in the mail service; resending mail \
             with an unknown outcome is forbidden",
        )),
    ))
}

fn calendar_row(gaps: &mut Vec<String>) -> Value {
    gaps.push("calendar: no calendar source table in this database".to_owned());
    service_row(
        "calendar",
        observed("unknown", "no calendar source in this boundary"),
        json!({"state": "unknown", "detail": "no calendar rows"}),
        None,
        None,
        queue_state(None, None),
        None,
        vec![],
        vec![],
        Some(observation_only(
            "booking limits and sync pauses run in the calendar service; existing \
             bookings are never cancelled from the services map",
        )),
    )
}

async fn comms_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "user_notification").await? {
        gaps.push("comms: user_notification is missing".to_owned());
        return Ok(service_row(
            "comms",
            observed("unknown", "notification rows are missing"),
            json!({"state": "unknown", "detail": "no notification rows"}),
            None,
            None,
            queue_state(None, None),
            None,
            vec![],
            vec![],
            Some(observation_only(
                "delivery runs in the notification service; unknown-outcome sends \
                 are never replayed from this boundary",
            )),
        ));
    }
    let queue = pending_queue(
        conn,
        "user_notification",
        "sent = FALSE AND deleted_at IS NULL",
        &["created_at"],
    )
    .await?;
    let failed_24h = if table_present(conn, "notification_message_receipt").await?
        && column_present(conn, "notification_message_receipt", "failed_at").await?
    {
        count_rows(
            conn,
            "notification_message_receipt",
            "failed AND failed_at >= $1",
            Some(since),
        )
        .await?
    } else {
        gaps.push("comms: notification_message_receipt is missing; failures unknown".to_owned());
        None
    };
    let people = count_rows(conn, "user_notification", "created_at >= $1", Some(since)).await?;
    Ok(service_row(
        "comms",
        observed("available", "notification rows are flowing"),
        json!({"state": "partial", "detail": "user notifications and delivery receipts; connection state is not visible here"}),
        failed_24h,
        None,
        queue_state(queue, None),
        people,
        vec![limit(
            "broadcast rate",
            "messages",
            "per source per minute",
            "enforced in the notification service; safety notifications are never suppressed",
        )],
        vec![],
        Some(observation_only(
            "rate limits and connection curbs run in the notification service; \
             unknown-outcome sends are never replayed from this boundary",
        )),
    ))
}

async fn agents_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "owner_reporting_query_log").await? {
        gaps.push("agents: owner_reporting_query_log is missing".to_owned());
        return Ok(service_row(
            "agents",
            observed("unknown", "operation facts are missing"),
            json!({"state": "unknown", "detail": "no operation facts"}),
            None,
            None,
            queue_state(
                None,
                Some("agent runs queue in the agent runtime, not in this database"),
            ),
            None,
            vec![],
            vec![],
            Some(observation_only(
                "stopping new runs or cancelling a run executes in the agent runtime \
                 boundary, not from the services map",
            )),
        ));
    }
    let row = sqlx::query(
        "SELECT COALESCE(COUNT(*), 0)::bigint AS operations,
                COUNT(*) FILTER (WHERE result <> 'ok')::bigint AS errors,
                percentile_cont(0.5) WITHIN GROUP (ORDER BY latency_ms)::bigint AS p50,
                percentile_cont(0.95) WITHIN GROUP (ORDER BY latency_ms)::bigint AS p95,
                COUNT(DISTINCT executor_account_id)::bigint AS people
         FROM owner_reporting_query_log
         WHERE occurred_at >= $1 AND agent IS NOT NULL AND erased_at IS NULL",
    )
    .bind(since)
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let operations: i64 = row.try_get("operations").map_err(ChangeError::Database)?;
    let errors: i64 = row.try_get("errors").map_err(ChangeError::Database)?;
    let p50: Option<i64> = row.try_get("p50").map_err(ChangeError::Database)?;
    let p95: Option<i64> = row.try_get("p95").map_err(ChangeError::Database)?;
    let people: i64 = row.try_get("people").map_err(ChangeError::Database)?;
    let orphaned = if table_present(conn, "owner_team_open_jobs").await?
        && column_present(conn, "owner_team_open_jobs", "orphaned").await?
    {
        count_rows(conn, "owner_team_open_jobs", "orphaned", None).await?
    } else {
        gaps.push("agents: owner_team_open_jobs is missing; orphaned runs unknown".to_owned());
        None
    };
    Ok(service_row(
        "agents",
        observed(
            "available",
            format!("{operations} agent operations in window"),
        ),
        json!({"state": "partial", "detail": "agent operations, errors and latency; runtime parallelism is not visible here"}),
        Some(errors + orphaned.unwrap_or(0)),
        Some(json!({"p50_ms": p50, "p95_ms": p95})),
        queue_state(
            None,
            Some("agent runs queue in the agent runtime, not in this database"),
        ),
        Some(people),
        vec![
            limit(
                "concurrent runs",
                "runs",
                "per team",
                "enforced in the agent runtime; not readable from this boundary",
            ),
            limit(
                "run budget",
                "currency units",
                "per run window",
                "fixed before the run; overruns never auto-charge",
            ),
        ],
        vec![],
        Some(observation_only(
            "stopping new runs, cancelling a run or curbing tools executes in the \
             agent runtime boundary with its own confirmation",
        )),
    ))
}

fn search_row(gaps: &mut Vec<String>) -> Value {
    gaps.push("search: no search queue table in this database".to_owned());
    service_row(
        "search",
        observed("unknown", "no search source in this boundary"),
        json!({"state": "unknown", "detail": "no search rows"}),
        None,
        None,
        queue_state(None, None),
        None,
        vec![],
        vec![],
        Some(observation_only(
            "pausing a source or replaying a safe reprocessing runs in the search \
             service without widening visibility",
        )),
    )
}

async fn integrations_row(
    conn: &mut PgConnection,
    since: DateTime<Utc>,
    gaps: &mut Vec<String>,
) -> Result<Value, ChangeError> {
    if !table_present(conn, "domain_outbox").await? {
        gaps.push("integrations: domain_outbox is missing".to_owned());
        return Ok(service_row(
            "integrations",
            observed("unknown", "integration outbox is missing"),
            json!({"state": "unknown", "detail": "no outbox rows"}),
            None,
            None,
            queue_state(None, None),
            None,
            vec![],
            vec![],
            Some(observation_only(
                "revoking a connection runs in the integration boundary; a successful \
                 delivery is never repeated from this boundary",
            )),
        ));
    }
    let created_24h = count_rows(conn, "domain_outbox", "created_at >= $1", Some(since))
        .await?
        .unwrap_or(0);
    let queue = pending_queue(
        conn,
        "domain_outbox",
        "published_at IS NULL",
        &["created_at"],
    )
    .await?;
    Ok(service_row(
        "integrations",
        observed("available", "integration outbox is flowing"),
        json!({"state": "partial", "detail": format!("outbox backlog by age; {created_24h} events in window; per-connection rights are not visible here")}),
        None,
        None,
        queue_state(queue, None),
        None,
        vec![limit(
            "webhook delivery",
            "deliveries",
            "per connection per minute",
            "enforced in the integration boundary; secrets never leave it",
        )],
        vec![],
        Some(observation_only(
            "revoking a connection, curbing delivery or replaying one unambiguously \
             unexecuted event runs in the integration boundary; a successful delivery \
             is never repeated",
        )),
    ))
}

fn gateway_row(gaps: &mut Vec<String>) -> Value {
    gaps.push("gateway: no gateway client is configured in the owner services boundary".to_owned());
    service_row(
        "gateway",
        observed("unknown", "no gateway client in this boundary"),
        json!({"state": "unknown", "detail": "no gateway rows"}),
        None,
        None,
        queue_state(
            None,
            Some("provider queues live behind the gateway, not in this database"),
        ),
        None,
        vec![],
        vec![],
        Some(observation_only(
            "closing a model or route for a scope runs in the inference boundary with \
             its own confirmation and never sends a paid probe by default",
        )),
    )
}

async fn infra_row(conn: &mut PgConnection, gaps: &mut Vec<String>) -> Result<Value, ChangeError> {
    let mut detail = String::from("pool telemetry and reporting-source freshness");
    let mut health = observed("available", "dependency signals are flowing");
    if table_present(conn, "physical_pool_state").await? {
        let stale: i64 = sqlx::query(
            "SELECT COALESCE(COUNT(*), 0)::bigint AS n FROM physical_pool_state
             WHERE limit_bytes IS NULL OR usage_bytes IS NULL OR observed_at < $1",
        )
        .bind(Utc::now() - Duration::seconds(PHYSICAL_POOL_FRESH_SECS))
        .fetch_one(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .try_get("n")
        .map_err(ChangeError::Database)?;
        if stale > 0 {
            health = observed(
                "degraded",
                "physical pool telemetry is unknown or stale; strict writes pause, \
                 accounting keeps working",
            );
        }
        detail.push_str("; pool telemetry present");
    } else {
        gaps.push("infra: physical_pool_state is missing; pool health unknown".to_owned());
    }
    if table_present(conn, "owner_reporting_source_health").await? {
        let cutoff = Utc::now() - SOURCE_STALE_AFTER;
        let stale_sources: Vec<String> = sqlx::query(
            "SELECT source FROM owner_reporting_source_health WHERE last_seen_at < $1 ORDER BY source",
        )
        .bind(cutoff)
        .fetch_all(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .iter()
        .map(|row| row.try_get::<String, _>("source").map_err(ChangeError::Database))
        .collect::<Result<_, _>>()?;
        if !stale_sources.is_empty() {
            gaps.push(format!(
                "infra: stale reporting sources (read as unknown, not zero): {}",
                stale_sources.join(", ")
            ));
        }
    } else {
        gaps.push("infra: owner_reporting_source_health is missing".to_owned());
    }
    Ok(service_row(
        "infra",
        health,
        json!({"state": "partial", "detail": detail}),
        None,
        None,
        queue_state(
            None,
            Some("infrastructure has no command queue; no server console is exposed"),
        ),
        None,
        vec![limit(
            "physical capacity",
            "bytes",
            "shared pool",
            "observed, never promised per account; strict writes pause on stale telemetry",
        )],
        vec![],
        Some(observation_only(
            "the map shows impact on services and report incompleteness; \
             no server console is exposed",
        )),
    ))
}

#[allow(clippy::too_many_arguments)]
fn service_row(
    service: &str,
    observed: Value,
    coverage: Value,
    errors_24h: Option<i64>,
    latency_ms: Option<Value>,
    queue: Value,
    affected_people: Option<i64>,
    limits: Vec<Value>,
    commands: Vec<Value>,
    observation_only: Option<Value>,
) -> Value {
    let mut row = json!({
        "service": service,
        "observed": observed,
        "coverage": coverage,
        "errors_24h": errors_24h,
        "latency_ms": latency_ms,
        "queue": queue,
        "affected_people": affected_people,
        "applicable_limits": limits,
        "supported_commands": commands,
    });
    if let Some(reason) = observation_only {
        row["observation_only"] = reason;
    }
    row
}

fn limit(resource: &str, unit: &str, window: &str, note: impl Into<String>) -> Value {
    json!({"resource": resource, "unit": unit, "window": window, "note": note.into()})
}

// ---------------------------------------------------------------------------
// Supported command: team_storage.set_member_contribution_cap (R62-R64, AE15)
// ---------------------------------------------------------------------------

/// Set (raise or lower) one account's consented storage contribution to one
/// team. Lowering below the covered usage moves the team into non-destructive
/// deficit mode: new team writes are rejected locally, everything else keeps
/// working, and no bytes are deleted. Members are never removed.
#[derive(Deserialize)]
#[serde(tag = "action")]
enum ServiceCommand {
    #[serde(rename = "team_storage.set_member_contribution_cap")]
    SetMemberContributionCap {
        team_id: Uuid,
        account_id: Uuid,
        cap_bytes: i64,
        confirm: bool,
    },
}

pub(crate) struct Prepared {
    team_id: Uuid,
    account_id: Uuid,
    cap_bytes: i64,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let ServiceCommand::SetMemberContributionCap {
        team_id,
        account_id,
        cap_bytes,
        confirm,
    } = ServiceCommand::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    // The outer preview/execute boundary already demands a signed passkey
    // assertion; the explicit flag additionally refuses accidental calls.
    if !confirm || team_id.is_nil() || account_id.is_nil() || cap_bytes < 0 {
        return Err(ChangeError::Invalid);
    }
    let before = contribution_snapshot(conn, team_id, account_id).await?;
    let predicted = predict_contribution(conn, team_id, account_id, cap_bytes).await?;
    let writes = if predicted.deficit_bytes > 0 {
        "blocked"
    } else {
        "allowed"
    };
    Ok((
        Change {
            target: team_id,
            before: json!({
                "action": SET_CONTRIBUTION_CAP,
                "team_id": team_id,
                "account_id": account_id,
                "consented_cap_bytes": before.consented_cap_bytes,
                "team_ceiling_bytes": before.ceiling_bytes,
                "team_deficit_bytes": before.deficit_bytes,
                "team_available_bytes": before.available_bytes,
            }),
            after: json!({
                "action": SET_CONTRIBUTION_CAP,
                "team_id": team_id,
                "account_id": account_id,
                "consented_cap_bytes": cap_bytes,
                "predicted_ceiling_bytes": predicted.ceiling_bytes,
                "predicted_deficit_bytes": predicted.deficit_bytes,
                "predicted_available_bytes": predicted.available_bytes,
                "team_writes": writes,
                "members_untouched": true,
            }),
        },
        Prepared {
            team_id,
            account_id,
            cap_bytes,
        },
    ))
}

struct ContributionSnapshot {
    consented_cap_bytes: i64,
    ceiling_bytes: i64,
    deficit_bytes: i64,
    available_bytes: i64,
}

async fn contribution_snapshot(
    conn: &mut PgConnection,
    team_id: Uuid,
    account_id: Uuid,
) -> Result<ContributionSnapshot, ChangeError> {
    let summary = team_summary_in_tx(conn, team_id)
        .await
        .map_err(quota_error)?;
    let consented: Option<i64> = if table_present(conn, "team_storage_contributions").await? {
        sqlx::query(
            "SELECT consented_cap_bytes FROM team_storage_contributions
             WHERE account_id = $1 AND team_id = $2",
        )
        .bind(account_id)
        .bind(team_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .map(|row| row.try_get::<i64, _>("consented_cap_bytes"))
        .transpose()
        .map_err(ChangeError::Database)?
    } else {
        None
    };
    Ok(ContributionSnapshot {
        consented_cap_bytes: consented.unwrap_or(0),
        ceiling_bytes: summary.ceiling_bytes,
        deficit_bytes: summary.deficit_bytes,
        available_bytes: summary.available_bytes,
    })
}

async fn predict_contribution(
    conn: &mut PgConnection,
    team_id: Uuid,
    account_id: Uuid,
    cap_bytes: i64,
) -> Result<ContributionSnapshot, ChangeError> {
    let summary = team_summary_in_tx(conn, team_id)
        .await
        .map_err(quota_error)?;
    let rows = sqlx::query(
        "SELECT c.account_id, s.quota_bytes, s.used_bytes, s.reserved_bytes, c.consented_cap_bytes
         FROM team_storage_contributions c
         JOIN storage_accounts s ON s.owner_kind = 'account' AND s.owner_id = c.account_id
         WHERE c.team_id = $1",
    )
    .bind(team_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;
    let mut inputs: Vec<ContributorCapacityInput> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.try_get("account_id").map_err(ChangeError::Database)?;
            let mut cap: i64 = row
                .try_get("consented_cap_bytes")
                .map_err(ChangeError::Database)?;
            if id == account_id {
                cap = cap_bytes;
            }
            Ok::<_, ChangeError>(ContributorCapacityInput {
                account_id: id,
                quota_bytes: row.try_get("quota_bytes").map_err(ChangeError::Database)?,
                used_bytes: row.try_get("used_bytes").map_err(ChangeError::Database)?,
                reserved_bytes: row
                    .try_get("reserved_bytes")
                    .map_err(ChangeError::Database)?,
                consented_cap_bytes: cap,
            })
        })
        .collect::<Result<_, _>>()?;
    if !inputs.iter().any(|input| input.account_id == account_id) {
        let account: (i64, i64, i64) = sqlx::query(
            "SELECT quota_bytes, used_bytes, reserved_bytes FROM storage_accounts
             WHERE owner_kind = 'account' AND owner_id = $1",
        )
        .bind(account_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(ChangeError::Database)?
        .map(|row| {
            Ok::<_, ChangeError>((
                row.try_get("quota_bytes").map_err(ChangeError::Database)?,
                row.try_get("used_bytes").map_err(ChangeError::Database)?,
                row.try_get("reserved_bytes")
                    .map_err(ChangeError::Database)?,
            ))
        })
        .transpose()?
        .ok_or(ChangeError::Missing)?;
        inputs.push(ContributorCapacityInput {
            account_id,
            quota_bytes: account.0,
            used_bytes: account.1,
            reserved_bytes: account.2,
            consented_cap_bytes: cap_bytes,
        });
    }
    // Base, used and reserved come from the locked summary so the preview and
    // the apply below plan from the same numbers.
    let plan = compute_team_allocation_plan(
        summary.base_quota_bytes,
        summary.used_bytes,
        summary.reserved_bytes,
        &inputs,
    );
    let available = (plan.ceiling_bytes - summary.used_bytes - summary.reserved_bytes).max(0);
    Ok(ContributionSnapshot {
        consented_cap_bytes: cap_bytes,
        ceiling_bytes: plan.ceiling_bytes,
        deficit_bytes: plan.deficit_bytes,
        available_bytes: available,
    })
}

fn quota_error(error: StorageQuotaError) -> ChangeError {
    match error {
        StorageQuotaError::Database(error) => ChangeError::Database(error),
        StorageQuotaError::OwnerNotFound(_) => ChangeError::Missing,
        StorageQuotaError::InvalidContributionCap { .. }
        | StorageQuotaError::InvalidByteCount(_)
        | StorageQuotaError::AlreadyFundingAnotherTeam { .. } => ChangeError::Invalid,
        _ => ChangeError::Conflict,
    }
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let contribution =
            set_contribution_in_tx(conn, self.account_id, self.team_id, self.cap_bytes)
                .await
                .map_err(quota_error)?;
        let summary = team_summary_in_tx(conn, self.team_id)
            .await
            .map_err(quota_error)?;
        Ok(json!({
            "team_id": self.team_id,
            "account_id": self.account_id,
            "command_id": command_id,
            "owner_account_id": owner,
            "consented_cap_bytes": contribution.consented_cap_bytes,
            "team_ceiling_bytes": summary.ceiling_bytes,
            "team_deficit_bytes": summary.deficit_bytes,
            "team_available_bytes": summary.available_bytes,
            "team_writes_blocked": summary.deficit_bytes > 0,
            "unaffected": "reads, exports, deficit paydown, personal writes and other teams \
                           keep working; no bytes were deleted and no member was removed",
        }))
    }
}

#[cfg(test)]
pub(crate) async fn preview(conn: &mut PgConnection, input: &Value) -> Result<Change, ChangeError> {
    prepare(conn, input).await.map(|(change, _)| change)
}

#[cfg(test)]
pub(crate) async fn execute(
    conn: &mut PgConnection,
    owner: Uuid,
    command_id: Uuid,
    input: &Value,
) -> Result<Value, ChangeError> {
    let (_, prepared) = prepare(conn, input).await?;
    prepared.apply(conn, owner, command_id).await
}
