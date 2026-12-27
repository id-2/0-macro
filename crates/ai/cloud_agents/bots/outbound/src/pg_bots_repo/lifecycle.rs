//! Stored pauses and deletions of bots.

use super::PgBotsRepo;
use anyhow::Context;
use bot_id::BotId;
use bots_core::{
    lifecycle::{BotDeletion, BotLifecycleRepo, BotPause, BotPausedBy, BotPauses},
    ports::BotError,
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

/// The pause the columns of a `bots` row describe.
pub(super) fn pause_from_columns(
    paused_at: Option<DateTime<Utc>>,
    paused_by: Option<&str>,
    paused_by_bot_id: Option<Uuid>,
) -> Option<BotPause> {
    let by = if paused_by == Some("owner") {
        BotPausedBy::Owner
    } else {
        BotPausedBy::Program {
            bot_id: paused_by_bot_id.map(BotId::new_from_uuid),
        }
    };
    paused_at.map(|at| BotPause { at, by })
}

/// The bot's pause, read inside the caller's transaction.
pub(super) async fn pause_of(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    bot_id: BotId,
) -> anyhow::Result<Option<BotPause>> {
    let row = sqlx::query!(
        "SELECT paused_at, paused_by, paused_by_bot_id FROM bots WHERE id = $1",
        bot_id.as_uuid(),
    )
    .fetch_one(&mut **tx)
    .await
    .context("failed to read the bot's pause")?;
    Ok(pause_from_columns(
        row.paused_at,
        row.paused_by.as_deref(),
        row.paused_by_bot_id,
    ))
}

/// Record, in the transaction that deletes them, that the users' own bots
/// among `bot_ids` that ran as agents are being deleted, and drop their
/// proposals. Other bots keep nothing elsewhere.
pub(super) async fn begin_deletions(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    bot_ids: &[Uuid],
) -> anyhow::Result<()> {
    sqlx::query!(
        r#"
        INSERT INTO bot_deletions (bot_id, user_id)
        SELECT b.id, b.owner_user_id
        FROM bots b
        WHERE b.id = ANY($1)
          AND b.owner_user_id IS NOT NULL
          AND (
              b.has_agent
              OR EXISTS (SELECT 1 FROM agent_configs a WHERE a.bot_id = b.id)
          )
        ON CONFLICT (bot_id) DO NOTHING
        "#,
        bot_ids,
    )
    .execute(&mut **tx)
    .await
    .context("failed to record that bots are being deleted")?;
    sqlx::query!(
        "DELETE FROM bot_change_proposals WHERE bot_id = ANY($1)",
        bot_ids,
    )
    .execute(&mut **tx)
    .await
    .context("failed to drop the deleted bots' proposals")?;
    Ok(())
}

fn deletion(bot_id: Uuid, user_id: String, finished: bool) -> anyhow::Result<BotDeletion> {
    Ok(BotDeletion {
        bot_id: BotId::new_from_uuid(bot_id),
        user_id: RoxUserIdStr::try_from(user_id)
            .with_context(|| format!("the deletion of bot {bot_id} holds an invalid user id"))?,
        finished,
    })
}

impl BotLifecycleRepo for PgBotsRepo {
    async fn pause(
        &self,
        bot_id: BotId,
        by: BotPausedBy,
    ) -> Result<Option<BotPause>, anyhow::Error> {
        let (paused_by, by_bot) = match by {
            BotPausedBy::Owner => ("owner", None),
            BotPausedBy::Program { bot_id } => ("program", bot_id),
        };
        // Every expression reads the row as it was, so the three move together.
        let row = sqlx::query!(
            r#"
            UPDATE bots
            SET paused_by = CASE WHEN paused_at IS NULL THEN $2 ELSE paused_by END,
                paused_by_bot_id = CASE WHEN paused_at IS NULL THEN $3 ELSE paused_by_bot_id END,
                paused_at = COALESCE(paused_at, now())
            WHERE id = $1
              AND deleted_at IS NULL
            RETURNING paused_at, paused_by, paused_by_bot_id
            "#,
            bot_id.as_uuid(),
            paused_by,
            by_bot.map(BotId::as_uuid),
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to pause the bot")?;
        Ok(row.and_then(|row| {
            pause_from_columns(
                row.paused_at,
                row.paused_by.as_deref(),
                row.paused_by_bot_id,
            )
        }))
    }

    async fn resume(&self, bot_id: BotId) -> Result<(), anyhow::Error> {
        sqlx::query!(
            r#"
            UPDATE bots
            SET paused_at = NULL, paused_by = NULL, paused_by_bot_id = NULL
            WHERE id = $1 AND paused_at IS NOT NULL
            "#,
            bot_id.as_uuid(),
        )
        .execute(&self.pool)
        .await
        .context("failed to resume the bot")?;
        Ok(())
    }

    async fn deletion(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<Option<BotDeletion>, anyhow::Error> {
        sqlx::query!(
            r#"
            SELECT bot_id, user_id, finished_at IS NOT NULL AS "finished!"
            FROM bot_deletions
            WHERE bot_id = $1 AND user_id = $2
            "#,
            bot_id.as_uuid(),
            user.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to read the bot's deletion")?
        .map(|row| deletion(row.bot_id, row.user_id, row.finished))
        .transpose()
    }

    async fn unfinished_deletions(
        &self,
        before: DateTime<Utc>,
        limit: u16,
    ) -> Result<Vec<BotDeletion>, anyhow::Error> {
        sqlx::query!(
            r#"
            SELECT bot_id, user_id
            FROM bot_deletions
            WHERE finished_at IS NULL AND started_at < $1
            ORDER BY started_at
            LIMIT $2
            "#,
            before,
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await
        .context("failed to list unfinished bot deletions")?
        .into_iter()
        .map(|row| deletion(row.bot_id, row.user_id, false))
        .collect()
    }

    async fn finish_deletion(&self, bot_id: BotId) -> Result<(), anyhow::Error> {
        sqlx::query!(
            "UPDATE bot_deletions SET finished_at = now() WHERE bot_id = $1 AND finished_at IS NULL",
            bot_id.as_uuid(),
        )
        .execute(&self.pool)
        .await
        .context("failed to record a finished bot deletion")?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl BotPauses for PgBotsRepo {
    async fn is_paused(&self, bot_id: BotId) -> Result<bool, BotError> {
        // Built-in agents have no row.
        let stopped = sqlx::query_scalar!(
            r#"
            SELECT (paused_at IS NOT NULL OR deleted_at IS NOT NULL) AS "stopped!"
            FROM bots
            WHERE id = $1
            "#,
            bot_id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .context("failed to read whether the bot is paused")?;
        Ok(stopped.unwrap_or(false))
    }
}
