//! Stopping a personal bot's sessions when it is paused or deleted.

use std::sync::Arc;

use agent_session_core::tool_actions::{SessionAction, SessionActions};
use anyhow::Context;
use bot_id::BotId;
use bots_core::lifecycle::{BotRuns, RunsToStop};
use entity_registry_db_utils::touch_updated;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// Finds a bot's sessions in Postgres and stops them through the service that
/// runs them, as their owner's own Stop button does. Stopping a turn also
/// cancels the approvals it waits for.
pub struct BotSessionRuns {
    pool: PgPool,
    actions: Arc<dyn SessionActions>,
}

impl BotSessionRuns {
    /// Compose the session table with the running sessions' controls.
    pub fn new(pool: PgPool, actions: Arc<dyn SessionActions>) -> Self {
        Self { pool, actions }
    }

    /// The bot's sessions with a turn under way. The unattended ones are its
    /// routines' runs.
    async fn running(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        runs: RunsToStop,
    ) -> Result<Vec<Uuid>, anyhow::Error> {
        sqlx::query_scalar!(
            r#"
            SELECT s.id
            FROM agent_session s
            INNER JOIN bots b ON b.id = s.bot_id
            WHERE s.bot_id = $1
              AND s.owner_id = $2
              AND b.personal
              AND s.archived_by IS NULL
              AND s.turn_state IN ('starting', 'running', 'blocked')
              AND ($3 OR s.source = 'routine')
            "#,
            bot_id.as_uuid(),
            owner.as_ref(),
            runs == RunsToStop::All,
        )
        .fetch_all(&self.pool)
        .await
        .context("failed to list the bot's running sessions")
    }
}

#[async_trait::async_trait]
impl BotRuns for BotSessionRuns {
    async fn stop(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        runs: RunsToStop,
    ) -> Result<(), anyhow::Error> {
        let mut failed = 0_usize;
        for session in self.running(owner, bot_id, runs).await? {
            // One session that cannot be reached leaves the others stopped.
            if let Err(error) = self
                .actions
                .execute(owner.clone(), session, SessionAction::Stop)
                .await
            {
                tracing::warn!(error = ?error, %session, %bot_id, "could not stop a bot's session");
                failed += 1;
            }
        }
        anyhow::ensure!(failed == 0, "{failed} of the bot's sessions did not stop");
        Ok(())
    }

    async fn close_chats(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), anyhow::Error> {
        let mut transaction = self
            .pool
            .begin()
            .await
            .context("begin archiving the bot's sessions")?;
        // An archived session takes no prompt, and one whose bot is deleted
        // cannot be restored.
        let archived = sqlx::query!(
            r#"
            UPDATE agent_session s
            SET archived_by = 'user'::agent_session_archive_cause,
                archived_at = now(),
                modified_at = now()
            FROM bots b
            WHERE b.id = s.bot_id
              AND b.personal
              AND s.bot_id = $1
              AND s.owner_id = $2
              AND s.archived_by IS NULL
            RETURNING s.id, s.modified_at
            "#,
            bot_id.as_uuid(),
            owner.as_ref(),
        )
        .fetch_all(&mut *transaction)
        .await
        .context("failed to archive the bot's sessions")?;
        for session in archived {
            // A session without a registry row has nothing to record.
            touch_updated(&mut transaction, session.id, session.modified_at)
                .await
                .map_err(|error| {
                    anyhow::anyhow!("failed to record that a session was archived: {error:?}")
                })?;
        }
        transaction
            .commit()
            .await
            .context("commit archiving the bot's sessions")
    }
}
