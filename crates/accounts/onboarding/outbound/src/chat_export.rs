//! Store export progress only; upload bytes never reach this adapter.

use agent_session_core::archive::{ArchiveImportError, ArchiveImportStatus, ArchiveSessionInput};
use agent_session_outbound::archive::import_archives;
use onboarding_core::chat_export::{
    ChatExportError, ChatExportJob, ChatExportRepo, ChatExportStatus, ImportCounts,
};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

/// PostgreSQL progress shared by every cognition replica.
#[derive(Clone)]
pub struct PgChatExportRepo {
    pool: PgPool,
}

impl PgChatExportRepo {
    /// Use the cognition service's existing database pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct JobRow {
    id: Uuid,
    status: String,
    processed: i32,
    total: Option<i32>,
    imported: i32,
    duplicates: i32,
    error_code: Option<String>,
    expired: bool,
}

impl JobRow {
    fn to_job(&self) -> Result<ChatExportJob, ChatExportError> {
        let (status, error) = match (self.status.as_str(), self.expired) {
            ("queued" | "processing", true) => {
                (ChatExportStatus::Failed, Some(ChatExportError::Expired))
            }
            ("queued", false) => (ChatExportStatus::Queued, None),
            ("processing", false) => (ChatExportStatus::Processing, None),
            ("complete", _) => (ChatExportStatus::Complete, None),
            ("failed", _) => (
                ChatExportStatus::Failed,
                Some(read_error(self.error_code.as_deref())),
            ),
            _ => return Err(ChatExportError::Unavailable),
        };
        Ok(ChatExportJob {
            job_id: self.id,
            status,
            processed: self.processed,
            total: self.total,
            imported: self.imported,
            duplicates: self.duplicates,
            error,
        })
    }
}

impl ChatExportRepo for PgChatExportRepo {
    async fn check_upload(&self, owner: &str, run_id: Uuid) -> Result<(), ChatExportError> {
        let active = sqlx::query_scalar::<_, bool>(
            "SELECT state = 'active' AND capability = 'cloud' AND rollback_started_at IS NULL
                    AND updated_at > clock_timestamp() - interval '24 hours'
             FROM byo_onboarding_run WHERE id = $1 AND user_id = $2",
        )
        .bind(run_id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        match active {
            Some(true) => Ok(()),
            Some(false) => Err(ChatExportError::InactiveRun),
            None => Err(ChatExportError::NotFound),
        }
    }

    async fn begin(&self, owner: &str, run_id: Uuid, job_id: Uuid) -> Result<(), ChatExportError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        // The run's lock is also used for completion and rollback. Recheck inactivity
        // after locking: authorization before reading the body is not write admission.
        sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM byo_onboarding_run WHERE id = $1 AND user_id = $2 FOR UPDATE",
        )
        .bind(run_id)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(ChatExportError::NotFound)?;
        let touched = sqlx::query(
            "UPDATE byo_onboarding_run SET updated_at = clock_timestamp()
             WHERE id = $1 AND state = 'active' AND capability = 'cloud' AND rollback_started_at IS NULL
               AND updated_at > clock_timestamp() - interval '24 hours'",
        )
        .bind(run_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if touched.rows_affected() == 0 {
            return Err(ChatExportError::InactiveRun);
        }

        let reserved = sqlx::query(
            "INSERT INTO byo_onboarding_chat_export (run_id, id)
             VALUES ($1, $2)
             ON CONFLICT (run_id) DO UPDATE SET
                id = EXCLUDED.id, status = EXCLUDED.status, expires_at = EXCLUDED.expires_at,
                processed = 0, total = NULL, imported = 0, duplicates = 0, error_code = NULL
             WHERE byo_onboarding_chat_export.status IN ('complete', 'failed')
                OR byo_onboarding_chat_export.expires_at <= clock_timestamp()",
        )
        .bind(run_id)
        .bind(job_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if reserved.rows_affected() == 0 {
            return Err(ChatExportError::InProgress);
        }
        tx.commit().await.map_err(storage)
    }

    async fn get(&self, owner: &str, job_id: Uuid) -> Result<ChatExportJob, ChatExportError> {
        sqlx::query_as::<_, JobRow>(
            "SELECT e.id, e.status, e.processed, e.total, e.imported, e.duplicates, e.error_code,
                    e.expires_at <= clock_timestamp() AS expired
             FROM byo_onboarding_chat_export e JOIN byo_onboarding_run r ON r.id = e.run_id
             WHERE e.id = $1 AND r.user_id = $2",
        )
        .bind(job_id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        .ok_or(ChatExportError::NotFound)?
        .to_job()
    }

    async fn latest(
        &self,
        owner: &str,
        run_id: Uuid,
    ) -> Result<Option<ChatExportJob>, ChatExportError> {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM byo_onboarding_run WHERE id = $1 AND user_id = $2",
        )
        .bind(run_id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        .ok_or(ChatExportError::NotFound)?;
        let row = sqlx::query_as::<_, JobRow>(
            "SELECT e.id, e.status, e.processed, e.total, e.imported, e.duplicates, e.error_code,
                    e.expires_at <= clock_timestamp() AS expired
             FROM byo_onboarding_chat_export e JOIN byo_onboarding_run r ON r.id = e.run_id
             WHERE e.run_id = $1 AND r.user_id = $2",
        )
        .bind(run_id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        row.as_ref().map(JobRow::to_job).transpose()
    }

    async fn update(&self, job: ChatExportJob) -> Result<(), ChatExportError> {
        let status = match job.status {
            ChatExportStatus::Queued => "queued",
            ChatExportStatus::Processing => "processing",
            ChatExportStatus::Complete => "complete",
            ChatExportStatus::Failed => "failed",
        };
        let updated = sqlx::query(
            "UPDATE byo_onboarding_chat_export
             SET status = $2, processed = $3, total = $4, imported = $5, duplicates = $6, error_code = $7
             WHERE id = $1 AND status IN ('queued', 'processing') AND expires_at > clock_timestamp()",
        )
        .bind(job.job_id)
        .bind(status)
        .bind(job.processed)
        .bind(job.total)
        .bind(job.imported)
        .bind(job.duplicates)
        .bind(job.error.map(persisted_error))
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        if updated.rows_affected() == 0 {
            return Err(ChatExportError::Expired);
        }
        Ok(())
    }

    async fn import(
        &self,
        owner: &str,
        run_id: Uuid,
        sessions: Vec<ArchiveSessionInput>,
    ) -> Result<ImportCounts, ChatExportError> {
        let result = import_archives(&self.pool, owner, run_id, sessions)
            .await
            .map_err(|error| match error {
                ArchiveImportError::Invalid(_) => ChatExportError::InvalidExport,
                ArchiveImportError::InactiveRun => ChatExportError::InactiveRun,
                ArchiveImportError::Storage(_) => ChatExportError::Unavailable,
            })?;
        let mut counts = ImportCounts {
            imported: 0,
            duplicates: 0,
        };
        for item in result.items {
            match item.status {
                ArchiveImportStatus::Added => counts.imported += 1,
                ArchiveImportStatus::Duplicate => counts.duplicates += 1,
            }
        }
        Ok(counts)
    }
}

fn storage(_: sqlx::Error) -> ChatExportError {
    // An error value can contain details from a statement; don't emit it to logs or clients.
    ChatExportError::Unavailable
}

fn persisted_error(error: ChatExportError) -> &'static str {
    match error {
        ChatExportError::InvalidArchive => "invalid_archive",
        ChatExportError::InvalidExport => "invalid_export",
        ChatExportError::TooLarge => "too_large",
        ChatExportError::InactiveRun | ChatExportError::NotFound => "inactive_run",
        ChatExportError::Expired => "expired",
        _ => "unavailable",
    }
}

fn read_error(code: Option<&str>) -> ChatExportError {
    match code {
        Some("invalid_archive") => ChatExportError::InvalidArchive,
        Some("invalid_export") => ChatExportError::InvalidExport,
        Some("too_large") => ChatExportError::TooLarge,
        Some("inactive_run") => ChatExportError::InactiveRun,
        Some("expired") => ChatExportError::Expired,
        _ => ChatExportError::Unavailable,
    }
}
