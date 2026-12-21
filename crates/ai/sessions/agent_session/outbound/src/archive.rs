//! Postgres store for display-only external transcripts and their provenance.

use agent_session_core::archive::{
    ArchiveContinuation, ArchiveDetail, ArchiveImportItem, ArchiveImportRequest,
    ArchiveImportResponse, ArchiveImportStatus, ArchiveMessageInput, ArchivePage, ArchiveSearch,
    ArchiveSessionInput, ArchiveStore, ArchiveSummary, validate_archive_batch,
};
use sqlx::{PgPool, Postgres, Row, Transaction, types::Json};
use uuid::Uuid;

pub use agent_session_core::archive::ArchiveImportError;

/// Shared importer for direct HTTP batches, MCP, and verified upload jobs.
/// `owner` must come from authentication or a trusted, previously admitted job.
pub async fn import_archives(
    pool: &PgPool,
    owner: &str,
    run_id: Uuid,
    sessions: Vec<ArchiveSessionInput>,
) -> Result<ArchiveImportResponse, ArchiveImportError> {
    validate_archive_batch(&sessions)?;
    match persist(pool, owner, run_id, sessions).await {
        Ok(Some(response)) => Ok(response),
        Ok(None) => Err(ArchiveImportError::InactiveRun),
        Err(error) => Err(ArchiveImportError::Storage(error.into())),
    }
}

async fn lock_session_id(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> Result<(), sqlx::Error> {
    // Same ID lock as the live insert trigger. Different session IDs can be
    // imported or opened concurrently.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 9002))")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn persist(
    pool: &PgPool,
    owner: &str,
    run_id: Uuid,
    sessions: Vec<ArchiveSessionInput>,
) -> Result<Option<ArchiveImportResponse>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let active = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM byo_onboarding_run
         WHERE id = $1 AND user_id = $2 AND state = 'active' AND rollback_started_at IS NULL
           AND updated_at > clock_timestamp() - interval '24 hours'
         FOR UPDATE",
    )
    .bind(run_id)
    .bind(owner)
    .fetch_optional(&mut *tx)
    .await?;
    if active.is_none() {
        return Ok(None);
    }

    let mut items = Vec::with_capacity(sessions.len());
    for (index, session) in sessions.into_iter().enumerate() {
        // The active run lock serializes imports for this owner. A repeated
        // batch does not need to serialize or index its transcript text again.
        if let Some(session_id) = sqlx::query_scalar(
            "SELECT id FROM byo_agent_session_archive
             WHERE owner_id = $1 AND source = $2 AND external_id = $3",
        )
        .bind(owner)
        .bind(&session.source)
        .bind(&session.external_id)
        .fetch_optional(&mut *tx)
        .await?
        {
            items.push(ArchiveImportItem {
                index,
                status: ArchiveImportStatus::Duplicate,
                session_id,
            });
            continue;
        }

        let id = Uuid::new_v4();
        lock_session_id(&mut tx, id).await?;
        let session_id = sqlx::query_scalar::<_, Uuid>(
            "WITH archive AS (
                 INSERT INTO byo_agent_session_archive
                     (id, owner_id, run_id, source, external_id, title, created_at, updated_at, messages)
                 SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9
                 WHERE NOT EXISTS (SELECT 1 FROM agent_session WHERE id = $1)
                   AND NOT EXISTS (SELECT 1 FROM byo_agent_session_continuation WHERE session_id = $1)
                 RETURNING id
             )
             INSERT INTO byo_onboarding_item (run_id, kind, item_key)
             SELECT $3, 'archive', id::text FROM archive
             RETURNING item_key::uuid",
        )
        .bind(id)
        .bind(owner)
        .bind(run_id)
        .bind(&session.source)
        .bind(&session.external_id)
        .bind(session.title)
        .bind(session.created_at)
        .bind(session.updated_at)
        .bind(Json(session.messages))
        .fetch_one(&mut *tx)
        .await?;
        items.push(ArchiveImportItem {
            index,
            status: ArchiveImportStatus::Added,
            session_id,
        });
    }
    sqlx::query("UPDATE byo_onboarding_run SET updated_at = clock_timestamp() WHERE id = $1")
        .bind(run_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(ArchiveImportResponse { items }))
}

/// Roll back the immutable archives this run added. Call with the owned
/// onboarding run locked `FOR UPDATE`, in the coordinator's rollback transaction.
/// Continuation links cascade; live sessions created later by a person are kept.
pub async fn rollback_onboarding_archives(
    tx: &mut Transaction<'_, Postgres>,
    owner: &str,
    run_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM byo_agent_session_archive a USING byo_onboarding_item i
         WHERE i.run_id = $1 AND i.kind = 'archive' AND a.id::text = i.item_key
           AND a.owner_id = $2 AND a.run_id = $1",
    )
    .bind(run_id)
    .bind(owner)
    .execute(&mut **tx)
    .await?;
    Ok(result.rows_affected())
}

/// Owner-only archive reads and continuation reservations.
#[derive(Clone)]
pub struct PgAgentArchives(PgPool);

impl PgAgentArchives {
    /// Create the archive repository.
    pub fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

fn summary(row: &sqlx::postgres::PgRow) -> Result<ArchiveSummary, sqlx::Error> {
    Ok(ArchiveSummary {
        id: row.try_get("id")?,
        source: row.try_get("source")?,
        title: row.try_get("title")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
        archived_at: row.try_get("archived_at")?,
    })
}

impl ArchiveStore for PgAgentArchives {
    async fn import(
        &self,
        owner: &str,
        request: ArchiveImportRequest,
    ) -> Result<ArchiveImportResponse, ArchiveImportError> {
        import_archives(&self.0, owner, request.run_id, request.sessions).await
    }

    async fn list(&self, owner: &str, search: ArchiveSearch) -> anyhow::Result<ArchivePage> {
        let (updated_at, id) = search.before.unzip();
        let rows = sqlx::query(
            "SELECT id, source, title, created_at, updated_at, archived_at
             FROM byo_agent_session_archive
             WHERE owner_id = $1
               AND ($2::timestamptz IS NULL OR (updated_at, id) < ($2, $3::uuid))
               AND ($4::text IS NULL OR search_text @@ plainto_tsquery('simple'::regconfig, $4))
             ORDER BY updated_at DESC, id DESC LIMIT $5",
        )
        .bind(owner)
        .bind(updated_at)
        .bind(id)
        .bind(search.query)
        .bind(i64::from(search.limit) + 1)
        .fetch_all(&self.0)
        .await?;
        let limit = search.limit as usize;
        let mut items = Vec::with_capacity(rows.len().min(limit));
        for row in rows.iter().take(limit) {
            items.push(summary(row)?);
        }
        let next_cursor = if rows.len() > limit {
            items
                .last()
                .map(|last| format!("{}~{}", last.updated_at.to_rfc3339(), last.id))
        } else {
            None
        };
        Ok(ArchivePage { items, next_cursor })
    }

    async fn read(&self, owner: &str, archive: Uuid) -> anyhow::Result<Option<ArchiveDetail>> {
        let row = sqlx::query(
            "SELECT id, source, title, created_at, updated_at, archived_at, messages
             FROM byo_agent_session_archive WHERE id = $1 AND owner_id = $2",
        )
        .bind(archive)
        .bind(owner)
        .fetch_optional(&self.0)
        .await?;
        Ok(row
            .map(|row| -> Result<_, sqlx::Error> {
                Ok(ArchiveDetail {
                    summary: summary(&row)?,
                    messages: row
                        .try_get::<Json<Vec<ArchiveMessageInput>>, _>("messages")?
                        .0,
                })
            })
            .transpose()?)
    }

    async fn reserve_continuation(
        &self,
        owner: &str,
        archive: Uuid,
        session: Uuid,
    ) -> anyhow::Result<ArchiveContinuation> {
        let mut tx = self.0.begin().await?;
        let visible = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM byo_agent_session_archive WHERE id = $1 AND owner_id = $2 FOR KEY SHARE",
        )
        .bind(archive)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await?;
        if visible.is_none() {
            return Ok(ArchiveContinuation::Missing);
        }
        lock_session_id(&mut tx, session).await?;
        let bound_archive = sqlx::query_scalar::<_, Uuid>(
            "SELECT archive_id FROM byo_agent_session_continuation WHERE session_id = $1",
        )
        .bind(session)
        .fetch_optional(&mut *tx)
        .await?;
        let live_owner =
            sqlx::query_scalar::<_, String>("SELECT owner_id FROM agent_session WHERE id = $1")
                .bind(session)
                .fetch_optional(&mut *tx)
                .await?;
        if bound_archive == Some(archive) {
            return Ok(match live_owner.as_deref() {
                Some(user) if user == owner => ArchiveContinuation::Open,
                Some(_) => ArchiveContinuation::Conflict,
                None => ArchiveContinuation::Reserved,
            });
        }
        if live_owner.is_some() || bound_archive.is_some() {
            return Ok(ArchiveContinuation::Conflict);
        }
        let inserted = sqlx::query(
            "INSERT INTO byo_agent_session_continuation (session_id, archive_id)
             SELECT $1, $2 WHERE NOT EXISTS (SELECT 1 FROM byo_agent_session_archive WHERE id = $1)",
        )
        .bind(session)
        .bind(archive)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(if inserted.rows_affected() == 1 {
            ArchiveContinuation::Reserved
        } else {
            ArchiveContinuation::Conflict
        })
    }

    async fn context_for_live(
        &self,
        owner: &str,
        live_session: Uuid,
    ) -> anyhow::Result<Option<Uuid>> {
        Ok(sqlx::query_scalar(
            "SELECT a.id FROM byo_agent_session_continuation c
             JOIN byo_agent_session_archive a ON a.id = c.archive_id
             JOIN agent_session s ON s.id = c.session_id AND s.owner_id = a.owner_id
             WHERE c.session_id = $1 AND a.owner_id = $2",
        )
        .bind(live_session)
        .bind(owner)
        .fetch_optional(&self.0)
        .await?)
    }
}
