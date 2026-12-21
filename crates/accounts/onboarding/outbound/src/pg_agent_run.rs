//! PostgreSQL persistence and write admission for AI-agent onboarding.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use onboarding_core::agent::{AdvanceStep, Capability, Client, Run, RunError, RunState};
use sqlx::{FromRow, PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

/// A state-machine rejection or unavailable persistence.
#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    /// The requested operation was not allowed for this run.
    #[error(transparent)]
    Run(#[from] RunError),
    /// Postgres did not execute the operation.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// A row does not match the persisted run contract.
    #[error("Invalid persisted onboarding run field: {0}")]
    InvalidRow(&'static str),
}

/// A server-verified MCP client connection.
#[derive(Debug, FromRow)]
pub struct Connection {
    /// Label from the authenticated client or OAuth grant.
    pub client_name: String,
    /// When this client was connected.
    pub connected_at: DateTime<Utc>,
}

/// Latest onboarding and connection status from one database snapshot.
#[derive(Debug)]
pub struct Snapshot {
    /// Latest detected client, if any.
    pub connection: Option<Connection>,
    /// Current run, or the last rolled-back run until the owner starts again.
    pub run: Option<RunSnapshot>,
}

/// Stored run plus data needed to render its progress.
#[derive(Debug)]
pub struct RunSnapshot {
    /// Unique run identifier.
    pub id: Uuid,
    /// Current state of the state machine.
    pub run: Run,
    /// Number of attributable imported items per kind.
    pub item_counts: BTreeMap<String, i64>,
    /// Number of edited items retained after rollback.
    pub preserved_count: i64,
    /// Whether the read timestamp exceeds the idle limit.
    pub expired: bool,
}

#[derive(FromRow)]
struct RunRow {
    id: Uuid,
    user_id: String,
    client: String,
    capability: String,
    state: String,
    completed_steps: Vec<String>,
    updated_at: DateTime<Utc>,
    rollback_started_at: Option<DateTime<Utc>>,
}

impl RunRow {
    fn into_run(self) -> Result<Run, RepoError> {
        Ok(Run {
            owner: self.user_id,
            client: self
                .client
                .parse()
                .map_err(|_| RepoError::InvalidRow("client"))?,
            capability: self
                .capability
                .parse()
                .map_err(|_| RepoError::InvalidRow("capability"))?,
            state: self
                .state
                .parse()
                .map_err(|_| RepoError::InvalidRow("state"))?,
            steps: self
                .completed_steps
                .iter()
                .map(|step| {
                    step.parse()
                        .map_err(|_| RepoError::InvalidRow("completed_steps"))
                })
                .collect::<Result<_, _>>()?,
            updated_at: self.updated_at,
            rollback_started_at: self.rollback_started_at,
        })
    }
}

#[derive(FromRow)]
struct SnapshotRow {
    id: Option<Uuid>,
    client: Option<String>,
    capability: Option<String>,
    state: Option<String>,
    completed_steps: Option<Vec<String>>,
    updated_at: Option<DateTime<Utc>>,
    rollback_started_at: Option<DateTime<Utc>>,
    preserved_count: Option<i64>,
    read_at: DateTime<Utc>,
    client_name: Option<String>,
    connected_at: Option<DateTime<Utc>>,
    item_counts: Json<BTreeMap<String, i64>>,
}

/// Read progress, counts and the verified signal without touching the idle timer.
pub async fn status(pool: &PgPool, owner: &str) -> Result<Snapshot, RepoError> {
    let r = sqlx::query_as::<_, SnapshotRow>(
        "SELECT r.*, c.client_name, c.connected_at, clock_timestamp() AS read_at,
             COALESCE((SELECT jsonb_object_agg(counts.kind, counts.count)
                FROM (SELECT kind, count(*) FROM byo_onboarding_item
                      WHERE run_id = r.id AND r.state <> 'rolled_back'
                        AND (kind NOT IN ('overview', 'task', 'table', 'view')
                             OR details->>'phase' = 'ready')
                      GROUP BY kind) AS counts), '{}'::jsonb) AS item_counts
         FROM (SELECT $1::text AS user_id) AS subject
         LEFT JOIN LATERAL (
             SELECT id, client, capability, state, completed_steps, updated_at,
                    rollback_started_at, preserved_count
             FROM byo_onboarding_run WHERE user_id = subject.user_id
             ORDER BY created_at DESC, id DESC LIMIT 1
         ) AS r ON true
         LEFT JOIN LATERAL (
             SELECT client_name, connected_at FROM byo_mcp_connection
             WHERE user_id = subject.user_id ORDER BY connected_at DESC, client_name LIMIT 1
         ) AS c ON true",
    )
    .bind(owner)
    .fetch_one(pool)
    .await?;
    let connection = r
        .client_name
        .zip(r.connected_at)
        .map(|(client_name, connected_at)| Connection {
            client_name,
            connected_at,
        });
    let run = if let Some(id) = r.id {
        let run = RunRow {
            id,
            user_id: owner.to_owned(),
            client: r.client.ok_or(RepoError::InvalidRow("client"))?,
            capability: r.capability.ok_or(RepoError::InvalidRow("capability"))?,
            state: r.state.ok_or(RepoError::InvalidRow("state"))?,
            completed_steps: r
                .completed_steps
                .ok_or(RepoError::InvalidRow("completed_steps"))?,
            updated_at: r.updated_at.ok_or(RepoError::InvalidRow("updated_at"))?,
            rollback_started_at: r.rollback_started_at,
        }
        .into_run()?;
        Some(RunSnapshot {
            id,
            expired: run.expired(r.read_at),
            run,
            item_counts: r.item_counts.0,
            preserved_count: r
                .preserved_count
                .ok_or(RepoError::InvalidRow("preserved_count"))?,
        })
    } else {
        None
    };
    Ok(Snapshot { connection, run })
}

/// Open an enrollment or resume the existing one. Only the person's Rox session
/// may renew a run past the inactivity limit.
pub async fn start(
    pool: &PgPool,
    owner: &str,
    agent: bool,
    client: Option<Client>,
    capability: Option<Capability>,
) -> Result<(), RepoError> {
    let mut tx = pool.begin().await?;
    // There may not yet be a row to lock. The account row exists for every
    // admitted principal; its lock serializes creation and binds the owner.
    sqlx::query_scalar::<_, String>("SELECT id FROM \"User\" WHERE id = $1 FOR NO KEY UPDATE")
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RunError::NotFound)?;
    let existing = sqlx::query_as::<_, RunRow>(
        "SELECT id, user_id, client, capability, state, completed_steps, updated_at, rollback_started_at
         FROM byo_onboarding_run WHERE user_id = $1 AND state <> 'rolled_back' FOR UPDATE",
    ).bind(owner).fetch_optional(&mut *tx).await?;
    let connection = sqlx::query_as::<_, Connection>(
        "SELECT client_name, connected_at FROM byo_mcp_connection WHERE user_id = $1
         ORDER BY connected_at DESC, client_name LIMIT 1",
    )
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?;
    let now = database_now(&mut tx).await?;
    match existing {
        Some(row) => {
            let id = row.id;
            let mut run = row.into_run()?;
            if run.rollback_started_at.is_some() {
                return Err(RunError::RollbackInProgress.into());
            }
            let expired = run.expired(now);
            if expired && agent {
                return Err(RunError::Expired.into());
            }
            let changed = run.start(connection.is_some(), agent, client, capability);
            let reopened = !agent && matches!(run.state, RunState::Waiting | RunState::Active);
            if changed || reopened {
                run.updated_at = now;
                save(&mut tx, id, &run).await?;
            }
        }
        None => {
            let client = client
                .or_else(|| {
                    connection
                        .as_ref()
                        .map(|connection| Client::from_label(&connection.client_name))
                })
                .unwrap_or_default();
            let mut run = Run::pending(
                owner.to_owned(),
                client,
                capability.unwrap_or_else(|| client.default_capability()),
                now,
            );
            run.start(connection.is_some(), agent, None, None);
            sqlx::query(
                "INSERT INTO byo_onboarding_run (id, user_id, client, capability, state, completed_steps, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            ).bind(Uuid::new_v4()).bind(owner).bind(run.client.as_ref()).bind(run.capability.as_ref())
                .bind(run.state.as_ref()).bind(step_names(&run)).bind(now).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Check ownership, expiry, and rollback status after locking a run row.
/// Callers must keep this transaction open through the item and provenance writes.
pub async fn lock_active(
    tx: &mut Transaction<'_, Postgres>,
    owner: &str,
    id: Uuid,
) -> Result<(), RepoError> {
    let run = lock_owned(tx, owner, id).await?;
    run.require_active(owner, database_now(tx).await?)?;
    Ok(())
}

/// Complete or explicitly skip one milestone atomically.
pub async fn advance(
    pool: &PgPool,
    owner: &str,
    id: Uuid,
    step: AdvanceStep,
) -> Result<(), RepoError> {
    let mut tx = pool.begin().await?;
    let mut run = lock_owned(&mut tx, owner, id).await?;
    if run.advance(owner, step, database_now(&mut tx).await?)? {
        if step == AdvanceStep::Complete
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM byo_onboarding_chat_export WHERE run_id = $1
             AND status IN ('queued', 'processing') AND expires_at > clock_timestamp())",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
        {
            return Err(RunError::UploadInProgress.into());
        }
        if matches!(step, AdvanceStep::Workspace | AdvanceStep::Complete)
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM byo_onboarding_item WHERE run_id = $1
             AND kind IN ('overview', 'task', 'table', 'view')
             AND (details->>'phase' = 'reserved' OR details->>'replacement' IS NOT NULL))",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
        {
            return Err(RunError::WorkspaceInProgress.into());
        }
        save(&mut tx, id, &run).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Commit a durable intake freeze before any item cleanup. Returns false when
/// the run has already been rolled back and no work remains.
pub async fn freeze_rollback(pool: &PgPool, owner: &str, id: Uuid) -> Result<bool, RepoError> {
    let mut tx = pool.begin().await?;
    let run = lock_owned(&mut tx, owner, id).await?;
    if run.state == RunState::RolledBack {
        return Ok(false);
    }
    if run.rollback_started_at.is_none() {
        sqlx::query(
            "UPDATE byo_onboarding_run SET rollback_started_at = clock_timestamp() WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Serialize repeated rollback requests, without holding the run row across
/// cleanup that may need a separate domain transaction.
pub async fn serialize_rollback(
    tx: &mut Transaction<'_, Postgres>,
    owner: &str,
    id: Uuid,
) -> Result<bool, RepoError> {
    let acquired = sqlx::query_scalar::<_, bool>(
        "SELECT pg_try_advisory_xact_lock(hashtextextended('byo-onboarding-rollback:' || $1::uuid::text, 0))",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if !acquired {
        return Err(RunError::RollbackInProgress.into());
    }
    let state = sqlx::query_scalar::<_, String>(
        "SELECT state FROM byo_onboarding_run WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(RunError::NotFound)?;
    Ok(state != RunState::RolledBack.as_ref())
}

/// Reacquire the owner's frozen run before atomic item deletion.
pub async fn lock_frozen(
    tx: &mut Transaction<'_, Postgres>,
    owner: &str,
    id: Uuid,
) -> Result<(), RepoError> {
    let run = lock_owned(tx, owner, id).await?;
    if run.state == RunState::RolledBack || run.rollback_started_at.is_none() {
        return Err(RepoError::InvalidRow("rollback_started_at"));
    }
    Ok(())
}

/// Commit final counters together with item removal in the caller's transaction.
pub async fn finish_rollback(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    preserved_count: u64,
) -> Result<(), RepoError> {
    let preserved_count =
        i64::try_from(preserved_count).map_err(|_| RepoError::InvalidRow("preserved_count"))?;
    sqlx::query("UPDATE byo_onboarding_run
        SET state = 'rolled_back', preserved_count = $2, updated_at = clock_timestamp() WHERE id = $1")
        .bind(id).bind(preserved_count).execute(&mut **tx).await?;
    Ok(())
}

async fn lock_owned(
    tx: &mut Transaction<'_, Postgres>,
    owner: &str,
    id: Uuid,
) -> Result<Run, RepoError> {
    sqlx::query_as::<_, RunRow>(
        "SELECT id, user_id, client, capability, state, completed_steps, updated_at, rollback_started_at
         FROM byo_onboarding_run WHERE id = $1 AND user_id = $2 FOR UPDATE",
    ).bind(id).bind(owner).fetch_optional(&mut **tx).await?.ok_or(RunError::NotFound)?.into_run()
}

async fn database_now(tx: &mut Transaction<'_, Postgres>) -> Result<DateTime<Utc>, RepoError> {
    Ok(sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&mut **tx)
        .await?)
}

fn step_names(run: &Run) -> Vec<&str> {
    run.steps.iter().map(AsRef::as_ref).collect()
}

async fn save(tx: &mut Transaction<'_, Postgres>, id: Uuid, run: &Run) -> Result<(), RepoError> {
    sqlx::query(
        "UPDATE byo_onboarding_run SET client = $2, capability = $3, state = $4,
             completed_steps = $5, updated_at = $6 WHERE id = $1",
    )
    .bind(id)
    .bind(run.client.as_ref())
    .bind(run.capability.as_ref())
    .bind(run.state.as_ref())
    .bind(step_names(run))
    .bind(run.updated_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
