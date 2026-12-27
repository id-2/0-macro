//! Bots' runs that wait for their owner, in `scheduled_action_run`.
//!
//! A waiting run keeps its routine's claim: the claim is dated so that it goes
//! stale only once the wait is over, which every reader of claims, on any
//! release, already takes into account.

use anyhow::{Context, Result};
use bot_id::BotId;
use chrono::{DateTime, Utc};
use rox_uuid::Uuid;
use sqlx::PgPool;
use sqlx::types::Json;

use crate::pg_event_run_repo::{PgEventRunRepo, close_run};
use crate::pg_scheduled_action_repo::ActionRow;
use crate::stored_json::without_nul;
use scheduled_action_core::block_reasons::BlockReason;
use scheduled_action_core::event_runs::{
    EventRunKey, EventRunRepository, FinalizationResult, FinalizeEventRun,
};
use scheduled_action_core::models::{MAX_ACTION_TIME, ScheduledAction};
use scheduled_action_core::run_lifecycle::RunStatus;
use scheduled_action_core::waiting_runs::{
    CLOSING_TIME, RunSoFar, TakenRun, WaitingRun, WaitingRuns,
};

#[cfg(test)]
mod test;

/// Postgres-backed [`WaitingRuns`].
#[derive(Clone)]
pub struct PgWaitingRuns {
    pool: PgPool,
    events: PgEventRunRepo,
}

impl PgWaitingRuns {
    /// Keep waiting runs in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self {
            events: PgEventRunRepo::new(pool.clone()),
            pool,
        }
    }
}

#[async_trait::async_trait]
impl WaitingRuns for PgWaitingRuns {
    async fn wait(&self, run: WaitingRun) -> Result<()> {
        let kept_until = run.until + CLOSING_TIME;
        let mut tx = self.pool.begin().await?;
        // The routine's row first, as every other writer of its runs.
        let held = sqlx::query!(
            "UPDATE scheduled_action SET claimed = $3 WHERE id = $1 AND claim_token = $2",
            run.action_id,
            run.run_id,
            kept_until - MAX_ACTION_TIME,
        )
        .execute(&mut *tx)
        .await?;
        anyhow::ensure!(held.rows_affected() == 1, "the run lost its routine");
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run SET deadline = $3
            WHERE action_id = $1 AND claim_token = $2 AND state = 'started'
            "#,
            run.action_id,
            run.run_id,
            kept_until,
        )
        .execute(&mut *tx)
        .await?;
        let waits = sqlx::query!(
            r#"
            UPDATE scheduled_action_run
            SET status = $2, waiting_since = now(), waiting_until = $3, waiting_state = $4
            WHERE run_id = $1 AND finished_at IS NULL
            "#,
            run.run_id,
            RunStatus::WaitingForOwner.as_str(),
            run.until,
            without_nul(serde_json::to_value(&run.so_far)?),
        )
        .execute(&mut *tx)
        .await?;
        anyhow::ensure!(waits.rows_affected() == 1, "the run ended before it waited");
        tx.commit().await?;
        Ok(())
    }

    async fn due(&self, now: DateTime<Utc>, limit: u16) -> Result<Vec<Uuid>> {
        // An answer given since its last turn started is news to a run, and
        // so is there being nothing left to wait for.
        Ok(sqlx::query_scalar!(
            r#"
            SELECT run.run_id
            FROM scheduled_action_run AS run
            JOIN scheduled_action AS routine ON routine.id = run.action_id
            WHERE run.waiting_until IS NOT NULL AND run.finished_at IS NULL
              AND (
                  run.waiting_until <= $1
                  OR run.stop_requested_at IS NOT NULL
                  OR $2 = ANY(routine.block_reasons)
                  OR EXISTS (
                      SELECT 1 FROM bot_action_requests AS asked
                      WHERE asked.agent_session_id = run.run_id
                        AND asked.status IN ('approved', 'denied')
                        AND asked.answered_at >= COALESCE(run.resumed_at, run.started_at)
                  )
                  OR EXISTS (
                      SELECT 1 FROM bot_browser_requests AS asked
                      WHERE asked.agent_session_id = run.run_id
                        AND asked.ended_at >= COALESCE(run.resumed_at, run.started_at)
                  )
                  OR NOT EXISTS (
                      SELECT 1 FROM bot_action_requests AS asked
                      WHERE asked.agent_session_id = run.run_id AND asked.status = 'pending'
                      UNION ALL
                      SELECT 1 FROM bot_browser_requests AS asked
                      WHERE asked.agent_session_id = run.run_id AND asked.status = 'waiting'
                  )
              )
            ORDER BY run.waiting_until
            LIMIT $3
            "#,
            now,
            BlockReason::BotPaused.as_str(),
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn take(&self, run: Uuid, now: DateTime<Utc>) -> Result<Option<TakenRun>> {
        let mut tx = self.pool.begin().await?;
        // Holding the claim is what makes the run this one: a routine claimed
        // again since has another run in progress.
        let action = sqlx::query_as!(
            ActionRow,
            r#"
            UPDATE scheduled_action SET claimed = $2
            WHERE claim_token = $1
              AND id = (SELECT action_id FROM scheduled_action_run WHERE run_id = $1)
              AND NOT EXISTS (
                  SELECT 1 FROM account_user_links link JOIN accounts account ON account.id = link.account_id
                  WHERE account.status = 'closed'
                    AND (link.user_profile_id = scheduled_action.owner
                         OR link.rox_user_id = (SELECT p.rox_user_id FROM "User" p WHERE p.id = scheduled_action.owner))
              )
            RETURNING id, owner, name, schedule, kind, timezone, task, claimed, created_at,
                      updated_at, next_run_at, enabled, trigger_type, event_filters,
                      configuration_revision, event_activated_at, trigger_config, run_visibility,
                      template_id, appearance AS "appearance: _", suggestion_id, description,
                      parent_id, created_by_run_id, child_key, paused_by_parent,
                      bot_id, bot_priority, bot_quiet, block_reasons
            "#,
            run,
            now,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(action) = action else {
            // Its claim went stale, its event was given up, or its owner's
            // account closed. Nothing goes on with it, and left open it would
            // come up in every pass.
            close_run(&mut tx, run, now).await?;
            tx.commit().await?;
            return Ok(None);
        };

        // The row the update locks still waits, so of two takers one gets it.
        let taken = sqlx::query!(
            r#"
            UPDATE scheduled_action_run AS run
            SET status = 'running', resumed_at = $2, waiting_until = NULL, waiting_state = NULL
            FROM scheduled_action_run AS before
            WHERE run.run_id = $1 AND before.run_id = run.run_id
              AND run.waiting_until IS NOT NULL AND run.finished_at IS NULL
            RETURNING run.started_at, before.resumed_at, run.stop_requested_at,
                      before.waiting_state AS "so_far: Json<RunSoFar>",
                      (SELECT bot_id FROM agent_session WHERE id = run.run_id) AS agent
            "#,
            run,
            now,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(taken) = taken else {
            tx.rollback().await?;
            return Ok(None);
        };
        let event = sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action_event_run SET deadline = $3
            WHERE action_id = $1 AND claim_token = $2 AND state = 'started'
            RETURNING event_id
            "#,
            action.id,
            run,
            now + MAX_ACTION_TIME,
        )
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;

        let action_id = action.id;
        Ok(Some(TakenRun {
            run_id: run,
            agent: taken.agent.map(BotId::new_from_uuid),
            action: ScheduledAction::try_from(action)?,
            started_at: taken.started_at,
            turn_started_at: taken.resumed_at.unwrap_or(taken.started_at),
            event: event
                .map(|event| {
                    anyhow::Ok(EventRunKey {
                        action_id,
                        event_id: event.try_into()?,
                    })
                })
                .transpose()?,
            so_far: taken.so_far.map(|so_far| so_far.0).unwrap_or_default(),
            stop_requested: taken.stop_requested_at.is_some(),
        }))
    }

    async fn finalize_event(&self, run: FinalizeEventRun) -> Result<FinalizationResult> {
        self.events
            .finalize(run)
            .await
            .map_err(|error| anyhow::anyhow!("{error}"))
            .context("could not finalize an event's run")
    }
}
