//! PostgreSQL implementation of the suggested edits
//! ([`SuggestedEditRepo`]).

use chrono::{DateTime, Utc};
use documents_core::suggested_edit::{
    Claimed, SuggestedEdit, SuggestedEditRepo, SuggestedEditStatus, WAITING_LIMIT,
};
use sqlx::PgPool;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// An accept older than this was interrupted: the editing worker is given
/// half as long.
const CLAIM_SECONDS: f64 = 60.0;

/// Suggested edits in RoxDB.
#[derive(Clone)]
pub struct PgSuggestedEditRepo {
    pool: PgPool,
}

impl PgSuggestedEditRepo {
    /// Build the repository over the primary pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct Row {
    message_id: Uuid,
    thread_id: Uuid,
    original_text: String,
    replacement_text: String,
    status: String,
    decided_by: Option<String>,
    decided_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    claimed_at: Option<DateTime<Utc>>,
}

impl TryFrom<Row> for SuggestedEdit {
    type Error = anyhow::Error;

    fn try_from(row: Row) -> anyhow::Result<Self> {
        Ok(Self {
            message_id: row.message_id,
            thread_id: row.thread_id,
            original_text: row.original_text,
            replacement_text: row.replacement_text,
            status: row.status.parse()?,
            decided_by: row.decided_by,
            decided_at: row.decided_at,
            created_at: row.created_at,
            claimed_at: row.claimed_at,
        })
    }
}

impl SuggestedEditRepo for PgSuggestedEditRepo {
    #[tracing::instrument(skip(self, original_text, replacement_text), err)]
    async fn insert(
        &self,
        message_id: Uuid,
        thread_id: Uuid,
        original_text: &str,
        replacement_text: &str,
    ) -> anyhow::Result<Option<SuggestedEdit>> {
        sqlx::query_as!(
            Row,
            r#"
            INSERT INTO document_suggested_edits
                (message_id, thread_id, original_text, replacement_text)
            SELECT $1, $2, $3, $4
            WHERE (
                SELECT count(*) FROM document_suggested_edits
                WHERE thread_id = $2 AND status = 'pending'
            ) < $5
            RETURNING message_id, thread_id, original_text, replacement_text, status,
                decided_by, decided_at, created_at, claimed_at
            "#,
            message_id,
            thread_id,
            original_text,
            replacement_text,
            WAITING_LIMIT,
        )
        .fetch_optional(&self.pool)
        .await?
        .map(TryInto::try_into)
        .transpose()
    }

    #[tracing::instrument(skip(self), err)]
    async fn remove(&self, message_id: Uuid) -> anyhow::Result<()> {
        sqlx::query!(
            "DELETE FROM document_suggested_edits WHERE message_id = $1",
            message_id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    #[tracing::instrument(skip(self), err)]
    async fn list(&self, thread_id: Uuid) -> anyhow::Result<Vec<SuggestedEdit>> {
        sqlx::query_as!(
            Row,
            r#"
            SELECT message_id, thread_id, original_text, replacement_text, status,
                decided_by, decided_at, created_at, claimed_at
            FROM document_suggested_edits
            WHERE thread_id = $1
            ORDER BY message_id
            "#,
            thread_id,
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(TryInto::try_into)
        .collect()
    }

    #[tracing::instrument(skip(self), err)]
    async fn claim(&self, message_id: Uuid) -> anyhow::Result<Claimed> {
        let mut transaction = self.pool.begin().await?;
        // Locks every suggestion of the discussion, always in the same order,
        // so two accepts of one text take turns here.
        let siblings = sqlx::query!(
            r#"
            SELECT message_id,
                (status = 'applying' AND claimed_at > now() - make_interval(secs => $2))
                    AS "running!"
            FROM document_suggested_edits
            WHERE thread_id = (
                SELECT thread_id FROM document_suggested_edits WHERE message_id = $1
            )
            ORDER BY message_id
            FOR UPDATE
            "#,
            message_id,
            CLAIM_SECONDS,
        )
        .fetch_all(&mut *transaction)
        .await?;
        let running = siblings.iter().any(|sibling| sibling.running);
        let claimed = if running {
            None
        } else {
            sqlx::query_as!(
                Row,
                r#"
                UPDATE document_suggested_edits
                SET status = 'applying', claimed_at = now()
                WHERE message_id = $1 AND status IN ('pending', 'applying')
                RETURNING message_id, thread_id, original_text, replacement_text, status,
                    decided_by, decided_at, created_at, claimed_at
                "#,
                message_id,
            )
            .fetch_optional(&mut *transaction)
            .await?
        };
        transaction.commit().await?;
        match claimed {
            Some(row) => Ok(Claimed::Yes(row.try_into()?)),
            None => self.undecided(message_id).await,
        }
    }

    #[tracing::instrument(skip_all, fields(message_id = %claimed.message_id), err)]
    async fn release(&self, claimed: &SuggestedEdit) -> anyhow::Result<()> {
        sqlx::query!(
            r#"
            UPDATE document_suggested_edits
            SET status = 'pending', claimed_at = NULL
            WHERE message_id = $1 AND status = 'applying' AND claimed_at = $2
            "#,
            claimed.message_id,
            claimed.claimed_at,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    #[tracing::instrument(skip_all, fields(message_id = %claimed.message_id), err)]
    async fn accept(&self, claimed: &SuggestedEdit, decided_by: &str) -> anyhow::Result<Claimed> {
        let accepted = sqlx::query_as!(
            Row,
            r#"
            UPDATE document_suggested_edits
            SET status = 'accepted', claimed_at = NULL, decided_by = $3, decided_at = now()
            WHERE message_id = $1 AND status = 'applying' AND claimed_at = $2
            RETURNING message_id, thread_id, original_text, replacement_text, status,
                decided_by, decided_at, created_at, claimed_at
            "#,
            claimed.message_id,
            claimed.claimed_at,
            decided_by,
        )
        .fetch_optional(&self.pool)
        .await?;
        match accepted {
            Some(row) => Ok(Claimed::Yes(row.try_into()?)),
            None => self.undecided(claimed.message_id).await,
        }
    }

    #[tracing::instrument(skip_all, fields(%message_id), err)]
    async fn reject(&self, message_id: Uuid, decided_by: &str) -> anyhow::Result<Claimed> {
        let rejected = sqlx::query_as!(
            Row,
            r#"
            UPDATE document_suggested_edits
            SET status = 'rejected', decided_by = $2, decided_at = now()
            WHERE message_id = $1 AND status = 'pending'
            RETURNING message_id, thread_id, original_text, replacement_text, status,
                decided_by, decided_at, created_at, claimed_at
            "#,
            message_id,
            decided_by,
        )
        .fetch_optional(&self.pool)
        .await?;
        match rejected {
            Some(row) => Ok(Claimed::Yes(row.try_into()?)),
            None => self.undecided(message_id).await,
        }
    }
}

impl PgSuggestedEditRepo {
    /// Why a suggestion could not be taken.
    async fn undecided(&self, message_id: Uuid) -> anyhow::Result<Claimed> {
        let row = sqlx::query_as!(
            Row,
            r#"
            SELECT message_id, thread_id, original_text, replacement_text, status,
                decided_by, decided_at, created_at, claimed_at
            FROM document_suggested_edits
            WHERE message_id = $1
            "#,
            message_id,
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(Claimed::Missing);
        };
        let edit = SuggestedEdit::try_from(row)?;
        Ok(match edit.status {
            SuggestedEditStatus::Pending | SuggestedEditStatus::Applying => Claimed::Busy,
            SuggestedEditStatus::Accepted | SuggestedEditStatus::Rejected => Claimed::Settled(edit),
        })
    }
}
