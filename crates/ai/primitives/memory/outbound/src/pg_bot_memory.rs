//! Storage of agents' own memory entries.
//!
//! Every write first locks the agent's row. Deleting an agent updates that row,
//! so an entry is either committed before the deletion, where its cleanup sees
//! it, or refused. The lock also makes the size limit exact.
use super::pg_memory_repo::{DbResult, PgMemoryRepo};
use bot_id::BotId;
use memory_core::{BotMemoryRepo, models::*, ports::*};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::{Postgres, Transaction};

impl BotMemoryRepo for PgMemoryRepo {
    #[tracing::instrument(skip_all, err)]
    async fn bot_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Option<Vec<BotMemoryEntry>>> {
        let owned = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                SELECT 1 FROM bots WHERE id = $1 AND owner_user_id = $2 AND deleted_at IS NULL
            ) AS "owned!""#,
            bot.as_uuid(),
            owner.as_ref()
        )
        .fetch_one(&self.inner)
        .await
        .db()?;
        if !owned {
            return Ok(None);
        }

        // Bounded by MAX_MEMORY_BYTES per agent.
        let entries = sqlx::query_as!(
            BotMemoryEntry,
            r#"
            SELECT id, content, source_session_id, created_at, updated_at
            FROM bot_memory_entries WHERE bot_id = $1 AND user_id = $2 ORDER BY id
            "#,
            bot.as_uuid(),
            owner.as_ref()
        )
        .fetch_all(&self.inner)
        .await
        .db()?;
        Ok(Some(entries))
    }

    #[tracing::instrument(skip_all, err)]
    async fn add_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
        content: &str,
        source: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        let mut tx = self.inner.begin().await.db()?;
        sqlx::query_scalar!(
            r#"
            SELECT id FROM bots WHERE id = $1 AND owner_user_id = $2 AND deleted_at IS NULL
            FOR NO KEY UPDATE
            "#,
            bot.as_uuid(),
            owner.as_ref()
        )
        .fetch_optional(&mut *tx)
        .await
        .db()?
        .ok_or(MemoryError::NoBotMemory)?;

        let existing = sqlx::query_as!(
            BotMemoryEntry,
            r#"
            SELECT id, content, source_session_id, created_at, updated_at
            FROM bot_memory_entries WHERE bot_id = $1 AND content = $2 ORDER BY id LIMIT 1
            "#,
            bot.as_uuid(),
            content
        )
        .fetch_optional(&mut *tx)
        .await
        .db()?;
        if let Some(existing) = existing {
            return Ok(existing);
        }

        // The id is generated under the lock, so entries sort in the order saved.
        let id = rox_uuid::generate_uuid_v7();
        check_size(&mut tx, bot.as_uuid(), id, content).await?;
        let saved = sqlx::query_as!(
            BotMemoryEntry,
            r#"
            INSERT INTO bot_memory_entries (id, user_id, bot_id, content, source_session_id)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, content, source_session_id, created_at, updated_at
            "#,
            id,
            owner.as_ref(),
            bot.as_uuid(),
            content,
            source
        )
        .fetch_one(&mut *tx)
        .await
        .db()?;
        tx.commit().await.db()?;
        Ok(saved)
    }

    #[tracing::instrument(skip_all, err)]
    async fn replace_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
        content: &str,
        source: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        let mut tx = self.inner.begin().await.db()?;
        let bot_id = sqlx::query_scalar!(
            r#"
            SELECT b.id FROM bot_memory_entries e JOIN bots b ON b.id = e.bot_id
            WHERE e.id = $1 AND e.user_id = $2 AND ($3::uuid IS NULL OR e.bot_id = $3)
              AND b.owner_user_id = $2 AND b.deleted_at IS NULL
            FOR NO KEY UPDATE OF b
            "#,
            id,
            owner.as_ref(),
            bot.map(|bot| bot.as_uuid())
        )
        .fetch_optional(&mut *tx)
        .await
        .db()?
        .ok_or(MemoryError::EntryNotFound)?;

        check_size(&mut tx, bot_id, id, content).await?;
        // The entry may have been deleted while this waited for the lock.
        let saved = sqlx::query_as!(
            BotMemoryEntry,
            r#"
            UPDATE bot_memory_entries
            SET content = $2, source_session_id = COALESCE($3, source_session_id), updated_at = NOW()
            WHERE id = $1
            RETURNING id, content, source_session_id, created_at, updated_at
            "#,
            id,
            content,
            source
        )
        .fetch_optional(&mut *tx)
        .await
        .db()?
        .ok_or(MemoryError::EntryNotFound)?;
        tx.commit().await.db()?;
        Ok(saved)
    }

    #[tracing::instrument(skip_all, err)]
    async fn delete_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
    ) -> Result<()> {
        let deleted = sqlx::query!(
            r#"
            DELETE FROM bot_memory_entries
            WHERE id = $1 AND user_id = $2 AND ($3::uuid IS NULL OR bot_id = $3)
            "#,
            id,
            owner.as_ref(),
            bot.map(|bot| bot.as_uuid())
        )
        .execute(&self.inner)
        .await
        .db()?;
        if deleted.rows_affected() == 0 {
            return Err(MemoryError::EntryNotFound);
        }
        Ok(())
    }

    #[tracing::instrument(skip_all, err)]
    async fn delete_all_for_bot(&self, owner: &RoxUserIdStr<'_>, bot: BotId) -> Result<u64> {
        let deleted = sqlx::query!(
            "DELETE FROM bot_memory_entries WHERE bot_id = $1 AND user_id = $2",
            bot.as_uuid(),
            owner.as_ref()
        )
        .execute(&self.inner)
        .await
        .db()?;
        Ok(deleted.rows_affected())
    }
}

/// Refuse `content` for the entry `id` when the agent's memory would outgrow
/// [`MAX_MEMORY_BYTES`]. Call with the agent's row locked.
async fn check_size(
    tx: &mut Transaction<'_, Postgres>,
    bot: Uuid,
    id: Uuid,
    content: &str,
) -> Result<()> {
    let others = sqlx::query_scalar!(
        r#"
        SELECT COALESCE(SUM(octet_length(content) + 1), 0)::bigint AS "bytes!"
        FROM bot_memory_entries WHERE bot_id = $1 AND id <> $2
        "#,
        bot,
        id
    )
    .fetch_one(&mut **tx)
    .await
    .db()?;
    let others = usize::try_from(others).unwrap_or(usize::MAX);
    if others.saturating_add(content.len()) > MAX_MEMORY_BYTES {
        return Err(MemoryError::InvalidContent);
    }
    Ok(())
}

#[cfg(test)]
mod test;
