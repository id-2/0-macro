//! Which personal bots bring their owners proposals, in
//! `bot_background_initiative`.

use anyhow::Result;
use bot_id::BotId;
use chrono::{DateTime, NaiveDate, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::initiative::{Initiative, InitiativeBot, InitiativeStore};
use sqlx::PgPool;

#[cfg(test)]
mod test;

/// Postgres-backed [`InitiativeStore`].
#[derive(Clone)]
pub struct PgInitiatives {
    pool: PgPool,
}

impl PgInitiatives {
    /// Keep them in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// What `bot` last proposed to its owner on its own.
    pub async fn last_proposal(&self, bot: BotId) -> Result<Option<String>> {
        let kept = sqlx::query_scalar!(
            "SELECT last_proposal FROM bot_background_initiative WHERE bot_id = $1",
            bot.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(kept.flatten())
    }

    /// Forget a deleted bot's initiative and what it proposed.
    pub async fn delete_for_bot(&self, bot: BotId) -> Result<()> {
        sqlx::query!(
            "DELETE FROM bot_background_initiative WHERE bot_id = $1",
            bot.as_uuid(),
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl InitiativeStore for PgInitiatives {
    async fn get(&self, owner: &RoxUserIdStr<'static>, bot: BotId) -> Result<Option<Initiative>> {
        Ok(sqlx::query_as!(
            Initiative,
            r#"
            SELECT COALESCE(initiative.enabled, FALSE) AS "enabled!",
                   initiative.last_day AS "last_day?",
                   initiative.last_proposed_at AS "last_proposed_at?"
            FROM bots AS bot
            LEFT JOIN bot_background_initiative AS initiative ON initiative.bot_id = bot.id
            WHERE bot.id = $1 AND bot.owner_user_id = $2 AND bot.personal
              AND bot.deleted_at IS NULL
            "#,
            bot.as_uuid(),
            owner.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn set_enabled(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        enabled: bool,
    ) -> Result<Option<Initiative>> {
        Ok(sqlx::query_as!(
            Initiative,
            r#"
            INSERT INTO bot_background_initiative (bot_id, enabled)
            SELECT id, $3 FROM bots
            WHERE id = $1 AND owner_user_id = $2 AND personal AND deleted_at IS NULL
            ON CONFLICT (bot_id) DO UPDATE
            SET enabled = EXCLUDED.enabled, updated_at = now()
            RETURNING enabled, last_day, last_proposed_at
            "#,
            bot.as_uuid(),
            owner.as_ref(),
            enabled,
        )
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn enabled(&self) -> Result<Vec<InitiativeBot>> {
        let rows = sqlx::query!(
            r#"
            SELECT bot.id, bot.owner_user_id AS "owner!", bot.name, agent.instructions,
                   initiative.last_day, initiative.last_proposal
            FROM bot_background_initiative AS initiative
            JOIN bots AS bot ON bot.id = initiative.bot_id
            JOIN agent_configs AS agent ON agent.bot_id = bot.id
            WHERE initiative.enabled AND bot.personal AND bot.owner_user_id IS NOT NULL
              AND bot.deleted_at IS NULL AND bot.paused_at IS NULL
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = bot.owner_user_id
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = bot.owner_user_id))
              )
            ORDER BY bot.id
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(InitiativeBot {
                    bot_id: BotId::new_from_uuid(row.id),
                    owner: RoxUserIdStr::try_from(row.owner)?,
                    name: row.name,
                    instructions: row.instructions,
                    last_day: row.last_day,
                    last_proposal: row.last_proposal,
                })
            })
            .collect()
    }

    async fn take_day(&self, bot: BotId, day: NaiveDate) -> Result<bool> {
        let taken = sqlx::query!(
            r#"
            UPDATE bot_background_initiative AS initiative
            SET last_day = $2
            FROM bots AS bot
            WHERE initiative.bot_id = $1 AND bot.id = initiative.bot_id
              AND initiative.enabled AND bot.deleted_at IS NULL AND bot.paused_at IS NULL
              AND (initiative.last_day IS NULL OR initiative.last_day < $2)
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = bot.owner_user_id
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = bot.owner_user_id))
              )
            "#,
            bot.as_uuid(),
            day,
        )
        .execute(&self.pool)
        .await?;
        Ok(taken.rows_affected() > 0)
    }

    async fn is_on(&self, bot: BotId) -> Result<bool> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM bot_background_initiative AS initiative
                JOIN bots AS bot ON bot.id = initiative.bot_id
                WHERE initiative.bot_id = $1 AND initiative.enabled
                  AND bot.deleted_at IS NULL AND bot.paused_at IS NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                      WHERE account.status = 'closed'
                        AND (link.user_profile_id = bot.owner_user_id
                             OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = bot.owner_user_id))
                  )
            ) AS "on!"
            "#,
            bot.as_uuid(),
        )
        .fetch_one(&self.pool)
        .await?)
    }

    async fn proposed(&self, bot: BotId, proposal: &str, at: DateTime<Utc>) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE bot_background_initiative
            SET last_proposal = $2, last_proposed_at = $3
            WHERE bot_id = $1
            "#,
            bot.as_uuid(),
            proposal,
            at,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
