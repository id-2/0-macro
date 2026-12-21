//! The user-owned bot an agent session runs, and the routine run it is
//! carrying out, for attributing what the session spends.

use std::pin::Pin;

use ai_usage_core::{BotSession, BotSessions, RoutineUsage};
use chrono::Utc;
use rox_uuid::Uuid;
use sqlx::PgPool;

use scheduled_action_core::models::MAX_ACTION_TIME;
use scheduled_action_core::usage::FOLLOW_UP_AFTER;

#[cfg(test)]
mod test;

/// Postgres-backed [`BotSessions`].
pub struct PgBotSessions {
    pool: PgPool,
}

impl PgBotSessions {
    /// Look sessions up in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn read(&self, agent_session_id: Uuid) -> anyhow::Result<Option<BotSession>> {
        let now = Utc::now();
        // A run's id is its session's. Its history record is written when it
        // ends, so a routine's session is running until the record exists and
        // for as long after as its last turns may still be recorded. A run cut
        // off without a record is over once its time limit has passed, counted
        // from when it last went on after a wait for its owner. While it waits
        // nothing works for it: what is said in its session then is talk, but
        // its last turn may still be recorded for a while, as after its end.
        // Only a run of the personal bot's own routine is held to the daily
        // limit; a routine that also does other work belongs to no bot.
        let row = sqlx::query!(
            r#"
            SELECT session.bot_id,
                   routine.id AS "routine_id?",
                   COALESCE(routine.parent_id, routine.id) AS root_id,
                   ((session.created_at >= $2 OR EXISTS (
                       SELECT 1 FROM scheduled_action_run AS resumed
                       WHERE resumed.run_id = session.id AND resumed.resumed_at >= $2
                   )) AND NOT EXISTS (
                       SELECT 1 FROM action_execution_record AS run
                       WHERE run.id = session.id AND run.end_time < $3
                   ) AND NOT EXISTS (
                       SELECT 1 FROM scheduled_action_run AS waiting
                       WHERE waiting.run_id = session.id AND waiting.waiting_until IS NOT NULL
                         AND (waiting.waiting_since < $3 OR (
                             session.turn_prompter_kind = 'user'
                             AND session.turn_prompter IS NOT DISTINCT FROM bot.owner_user_id
                         ))
                   )) AS "running!",
                   (bot.personal AND routine.bot_id IS NOT DISTINCT FROM session.bot_id)
                       AS "held_to_limit!"
            FROM agent_session AS session
            JOIN bots AS bot ON bot.id = session.bot_id AND bot.owner_user_id IS NOT NULL
            LEFT JOIN agent_session_source AS origin
                ON origin.id = session.source_id AND origin.kind = 'routine'
            LEFT JOIN scheduled_action AS routine ON routine.id = origin.routine_id
            WHERE session.id = $1
            "#,
            agent_session_id,
            now - MAX_ACTION_TIME - FOLLOW_UP_AFTER,
            now - FOLLOW_UP_AFTER,
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|row| {
            let routine = row.routine_id.zip(row.root_id).filter(|_| row.running);
            BotSession {
                bot_id: row.bot_id,
                held_to_limit: routine.is_some() && row.held_to_limit,
                running: routine.map(|(routine_id, root_id)| RoutineUsage {
                    routine_id,
                    root_id,
                    run_id: Some(agent_session_id),
                    step: None,
                }),
            }
        }))
    }
}

impl BotSessions for PgBotSessions {
    fn find(
        &self,
        agent_session_id: Uuid,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<BotSession>>> + Send + '_>> {
        Box::pin(self.read(agent_session_id))
    }
}
