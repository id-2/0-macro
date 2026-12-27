//! The bot side of routines, in `scheduled_action`: what blocks a personal
//! bot's routines and their preferences, and which agents are personal bots.

use anyhow::Result;
use bot_id::BotId;
use chrono::Utc;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::PgPool;

use crate::pg_scheduled_action_repo::stored_schedule;
use scheduled_action_core::block_reasons::{
    BlockReason, BlockScope, BotRoutineRepo, PersonalBots, RoutinePreferences,
};
use scheduled_action_core::event_runs::{CancellationReason, EventRunOutcome};
use scheduled_action_core::missing_apps::{RoutinesWaitingForApps, WaitingForApps};

#[cfg(test)]
pub(crate) mod test;

/// Postgres-backed [`BotRoutineRepo`], [`RoutinesWaitingForApps`] and
/// [`PersonalBots`].
#[derive(Clone)]
pub struct PgBotRoutines {
    pool: PgPool,
}

impl PgBotRoutines {
    /// Keep routines' bot side in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Bind the routines that only ask one of their owner's personal bots and
    /// belong to none: saved by a release from before bots had routines, which
    /// still runs while its successor starts, or for an agent that became a
    /// personal bot since. They keep running, unless their bot is paused. How
    /// many there were.
    #[tracing::instrument(name = "routine.bind_unbound", skip_all, err)]
    pub async fn bind_unbound(&self) -> Result<u64> {
        // As the migration that bound the ones there were.
        let bound = sqlx::query!(
            r#"
            WITH asks AS (
                SELECT routine.id, bot.id AS bot_id, bot.paused_at IS NOT NULL AS paused
                FROM scheduled_action AS routine
                JOIN bots AS bot
                    ON bot.personal
                    AND bot.deleted_at IS NULL
                    AND bot.owner_user_id = routine.owner
                    AND bot.id::TEXT = lower(CASE
                      WHEN routine.task -> 'steps' IS NULL
                          THEN routine.task #>> '{agent,bot_id}'
                      WHEN jsonb_typeof(routine.task -> 'steps') = 'array'
                          AND routine.task -> 'steps' -> 1 IS NULL
                          AND routine.task -> 'sub_routines' -> 0 IS NULL
                          AND routine.task #>> '{steps,0,type}' = 'agent'
                          THEN routine.task #>> '{steps,0,agent,bot_id}'
                  END)
                WHERE routine.bot_id IS NULL
                FOR UPDATE OF routine SKIP LOCKED
            )
            UPDATE scheduled_action AS routine
            SET bot_id = asks.bot_id,
                block_reasons = CASE
                    WHEN asks.paused THEN array_append(routine.block_reasons, $1)
                    ELSE routine.block_reasons
                END
            FROM asks
            WHERE routine.id = asks.id
            "#,
            BlockReason::BotPaused.as_str(),
        )
        .execute(&self.pool)
        .await?;
        Ok(bound.rows_affected())
    }

    /// The routines in `scope` that belong to a bot.
    async fn in_scope(&self, scope: &BlockScope) -> Result<Vec<Uuid>> {
        match scope {
            BlockScope::Routine(id) => Ok(vec![*id]),
            BlockScope::Bot { owner, bot_id } => self.routines_of_bot(owner, *bot_id).await,
            BlockScope::Owner { owner, priority } => {
                let priority: Option<&str> = priority.map(Into::into);
                Ok(sqlx::query_scalar!(
                    r#"
                    SELECT id FROM scheduled_action
                    WHERE owner = $1 AND bot_id IS NOT NULL
                      AND ($2::text IS NULL OR bot_priority = $2)
                    "#,
                    owner.as_ref(),
                    priority,
                )
                .fetch_all(&self.pool)
                .await?)
            }
        }
    }
}

#[async_trait::async_trait]
impl BotRoutineRepo for PgBotRoutines {
    async fn add_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        let routines = self.in_scope(scope).await?;
        Ok(sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action
            SET block_reasons = array_append(block_reasons, $2), updated_at = now()
            WHERE id = ANY($1) AND bot_id IS NOT NULL AND NOT $2 = ANY(block_reasons)
            RETURNING id
            "#,
            &routines,
            reason.as_str(),
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn clear_reason(&self, scope: &BlockScope, reason: BlockReason) -> Result<Vec<Uuid>> {
        let routines = self.in_scope(scope).await?;
        let mut tx = self.pool.begin().await?;
        if reason == BlockReason::Failures {
            sqlx::query!(
                r#"
                UPDATE scheduled_action SET consecutive_failures = 0
                WHERE id = ANY($1) AND consecutive_failures > 0
                "#,
                &routines,
            )
            .execute(&mut *tx)
            .await?;
        }
        // Locked in one order, so two that overlap can't wait on each other.
        let blocked = sqlx::query!(
            r#"
            SELECT id, schedule, timezone, trigger_type, trigger_config, next_run_at,
                   cardinality(array_remove(block_reasons, $2)) = 0 AS "unblocked!"
            FROM scheduled_action
            WHERE id = ANY($1) AND $2 = ANY(block_reasons)
            ORDER BY id
            FOR UPDATE
            "#,
            &routines,
            reason.as_str(),
        )
        .fetch_all(&mut *tx)
        .await?;

        let now = Utc::now();
        let mut cleared = Vec::with_capacity(blocked.len());
        for routine in blocked {
            // What came due while it was blocked stays missed.
            let mut next_run_at = routine.next_run_at;
            if routine.unblocked && next_run_at.is_some_and(|at| at <= now) {
                next_run_at = stored_schedule(
                    &routine.trigger_type,
                    routine.schedule,
                    routine.timezone,
                    routine.trigger_config,
                )?
                .and_then(|trigger| trigger.next_run_after(now));
            }
            sqlx::query!(
                r#"
                UPDATE scheduled_action
                SET block_reasons = array_remove(block_reasons, $2),
                    next_run_at = $3,
                    event_activated_at = CASE
                        WHEN $4 AND event_activated_at IS NOT NULL THEN $5
                        ELSE event_activated_at
                    END,
                    updated_at = now()
                WHERE id = $1
                "#,
                routine.id,
                reason.as_str(),
                next_run_at,
                routine.unblocked,
                now,
            )
            .execute(&mut *tx)
            .await?;
            if routine.unblocked {
                sqlx::query!(
                    r#"
                    UPDATE scheduled_action_event_run
                    SET state = 'finished', finished_at = $2, outcome = $3,
                        event_context = event_context #- '{github,payload}'
                    WHERE action_id = $1 AND state = 'pending'
                    "#,
                    routine.id,
                    now,
                    serde_json::to_value(EventRunOutcome::Cancelled {
                        reason: CancellationReason::Disabled,
                    })?,
                )
                .execute(&mut *tx)
                .await?;
            }
            cleared.push(routine.id);
        }
        tx.commit().await?;
        Ok(cleared)
    }

    async fn set_preferences(&self, id: Uuid, preferences: RoutinePreferences) -> Result<bool> {
        let priority: Option<&str> = preferences.priority.map(Into::into);
        let updated = sqlx::query!(
            r#"
            UPDATE scheduled_action
            SET bot_priority = COALESCE($2, bot_priority),
                bot_quiet = COALESCE($3, bot_quiet),
                updated_at = now()
            WHERE id = $1 AND bot_id IS NOT NULL
            "#,
            id,
            priority,
            preferences.quiet,
        )
        .execute(&self.pool)
        .await?;
        Ok(updated.rows_affected() > 0)
    }

    async fn routines_of_bot(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<Vec<Uuid>> {
        Ok(sqlx::query_scalar!(
            "SELECT id FROM scheduled_action WHERE bot_id = $1 AND owner = $2 ORDER BY id",
            bot_id.as_uuid(),
            owner.as_ref(),
        )
        .fetch_all(&self.pool)
        .await?)
    }
}

#[async_trait::async_trait]
impl RoutinesWaitingForApps for PgBotRoutines {
    async fn waiting_for_apps(&self) -> Result<Vec<WaitingForApps>> {
        let rows = sqlx::query!(
            r#"
            SELECT routine.id, routine.owner, routine.task
            FROM scheduled_action AS routine
            JOIN bots AS bot ON bot.id = routine.bot_id AND bot.deleted_at IS NULL
            WHERE $1 = ANY(routine.block_reasons)
            ORDER BY routine.owner, routine.id
            "#,
            BlockReason::MissingConnection.as_str(),
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(WaitingForApps {
                    id: row.id,
                    owner: RoxUserIdStr::try_from(row.owner)?,
                    task: row.task,
                })
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl PersonalBots for PgBotRoutines {
    async fn is_personal(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<bool> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM bots WHERE id = $1 AND owner_user_id = $2 AND personal
            ) AS "personal!"
            "#,
            bot_id.as_uuid(),
            owner.as_ref(),
        )
        .fetch_one(&self.pool)
        .await?)
    }

    async fn of_session(&self, session: Uuid) -> Result<Option<BotId>> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT bot.id
            FROM agent_session AS session
            JOIN bots AS bot ON bot.id = session.bot_id AND bot.personal
            WHERE session.id = $1
            "#,
            session,
        )
        .fetch_optional(&self.pool)
        .await?
        .map(BotId::new_from_uuid))
    }
}
