//! Outbound adapter implementing [`BotSkillSetRepo`] over `bot_skill_set`.

#[cfg(test)]
mod test;

use std::collections::HashSet;

use bot_id::BotId;
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

use skills_core::model::{BotSkill, SkillSetError};
use skills_core::ports::BotSkillSetRepo;

/// Bots' skill sets in Postgres.
#[derive(Clone)]
pub struct PgBotSkillSets {
    pool: PgPool,
}

impl PgBotSkillSets {
    /// Read and write skill sets through `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn storage(error: sqlx::Error) -> SkillSetError {
    SkillSetError::Storage(error.into())
}

impl BotSkillSetRepo for PgBotSkillSets {
    fn turned_off(&self, bot: BotId) -> BoxFuture<'_, Result<HashSet<Uuid>, SkillSetError>> {
        Box::pin(async move {
            let skills = sqlx::query_scalar!(
                "SELECT skill_id FROM bot_skill_set WHERE bot_id = $1 AND NOT enabled",
                bot.as_uuid(),
            )
            .fetch_all(&self.pool)
            .await
            .map_err(storage)?;
            Ok(skills.into_iter().collect())
        })
    }

    fn any_skill<'a>(&'a self, ids: &'a [Uuid]) -> BoxFuture<'a, Result<bool, SkillSetError>> {
        Box::pin(async move {
            // Documents keep their ids as text.
            let documents: Vec<String> = ids.iter().map(Uuid::to_string).collect();
            sqlx::query_scalar!(
                r#"
                SELECT EXISTS (SELECT 1 FROM skills WHERE id = ANY($1))
                    OR EXISTS (
                        SELECT 1 FROM document_sub_type
                        WHERE document_id = ANY($2) AND sub_type = 'skill'
                    ) AS "any!"
                "#,
                ids,
                &documents,
            )
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
        })
    }

    fn owns_bot<'a>(
        &'a self,
        user: &'a RoxUserIdStr<'a>,
        bot: BotId,
    ) -> BoxFuture<'a, Result<bool, SkillSetError>> {
        Box::pin(async move {
            sqlx::query_scalar!(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM bots
                    WHERE id = $1 AND owner_user_id = $2 AND deleted_at IS NULL
                ) AS "owned!"
                "#,
                bot.as_uuid(),
                user.as_ref(),
            )
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
        })
    }

    fn entries(&self, bot: BotId) -> BoxFuture<'_, Result<Vec<BotSkill>, SkillSetError>> {
        Box::pin(async move {
            sqlx::query_as!(
                BotSkill,
                r#"
                SELECT skill_id, enabled, updated_at
                FROM bot_skill_set
                WHERE bot_id = $1
                ORDER BY skill_id
                "#,
                bot.as_uuid(),
            )
            .fetch_all(&self.pool)
            .await
            .map_err(storage)
        })
    }

    fn set(
        &self,
        bot: BotId,
        skill_id: Uuid,
        enabled: bool,
    ) -> BoxFuture<'_, Result<BotSkill, SkillSetError>> {
        Box::pin(async move {
            sqlx::query_as!(
                BotSkill,
                r#"
                INSERT INTO bot_skill_set (bot_id, skill_id, enabled)
                VALUES ($1, $2, $3)
                ON CONFLICT (bot_id, skill_id) DO UPDATE SET
                    enabled    = EXCLUDED.enabled,
                    updated_at = now()
                RETURNING skill_id, enabled, updated_at
                "#,
                bot.as_uuid(),
                skill_id,
                enabled,
            )
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
        })
    }

    fn delete_all_for_bot(&self, bot: BotId) -> BoxFuture<'_, Result<u64, SkillSetError>> {
        Box::pin(async move {
            let deleted =
                sqlx::query!("DELETE FROM bot_skill_set WHERE bot_id = $1", bot.as_uuid())
                    .execute(&self.pool)
                    .await
                    .map_err(storage)?;
            Ok(deleted.rows_affected())
        })
    }
}
