//! Routines' runs, their trials included, in `scheduled_action_run`, and what
//! each did outside Rox, in `scheduled_action_run_external_action`.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rox_uuid::{Uuid, generate_uuid_v7};
use sqlx::{PgPool, Postgres, Transaction};

use crate::pg_scheduled_action_repo::{stored_schedule, stored_trigger};
use scheduled_action_core::block_reasons::BlockReason;
use scheduled_action_core::dry_run::{DefinitionDigest, DryRunRecords, StoredDryRun};
use scheduled_action_core::run_lifecycle::{
    BeginRun, ExternalAction, FAILURES_BEFORE_STOP, NewRun, RecordActionError, RunKey, RunLog,
    RunStatus,
};

#[cfg(test)]
mod test;

/// Most missed firings recorded for one run: a routine every few seconds
/// misses hundreds behind a long one.
const MAX_SKIPS_RECORDED: usize = 20;

/// Postgres-backed [`RunLog`].
#[derive(Clone)]
pub struct PgRunLog {
    pool: PgPool,
}

impl PgRunLog {
    /// Keep runs in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Allow a versioned preview to record its run in the claim transaction.
    pub(crate) async fn begin_on(
        tx: &mut Transaction<'_, Postgres>,
        run: NewRun,
    ) -> Result<BeginRun> {
        let key = run.key.to_string();
        // Its caller holds the routine's claim, so a run left open is one
        // whose process died.
        sqlx::query!(
            r#"
            UPDATE scheduled_action_run SET status = 'cancelled', finished_at = $3
            WHERE action_id = $1 AND run_key <> $2 AND finished_at IS NULL
            "#,
            run.action_id,
            key,
            run.started_at,
        )
        .execute(&mut **tx)
        .await?;
        let begun = sqlx::query_scalar!(
            r#"
            INSERT INTO scheduled_action_run
                (run_id, action_id, run_key, status, started_at,
                 dry_run, dry_run_by_person, dry_run_definition)
            VALUES ($1, $2, $3, 'running', $4, $5, $6, $7)
            ON CONFLICT ON CONSTRAINT scheduled_action_run_key_unique DO UPDATE
            SET run_id = EXCLUDED.run_id, status = 'running', started_at = EXCLUDED.started_at,
                reserved_micros = NULL, resumed_at = NULL, waiting_until = NULL,
                waiting_state = NULL, stop_requested_at = NULL
            WHERE scheduled_action_run.finished_at IS NULL AND $8
            RETURNING run_id
            "#,
            run.run_id,
            run.action_id,
            key,
            run.started_at,
            run.dry_run.is_some(),
            run.dry_run.is_some_and(|dry_run| dry_run.by_person),
            run.dry_run.map(|dry_run| dry_run.definition.to_string()),
            run.key.may_restart(),
        )
        .fetch_optional(&mut **tx)
        .await?;
        if begun.is_none() {
            return Ok(BeginRun::AlreadyRan);
        }

        let acted = sqlx::query_as!(
            ExternalAction,
            r#"
            SELECT kind, summary FROM scheduled_action_run_external_action
            WHERE action_id = $1 AND run_key = $2
            ORDER BY created_at, id
            "#,
            run.action_id,
            key,
        )
        .fetch_all(&mut **tx)
        .await?;
        Ok(if acted.is_empty() {
            BeginRun::Started
        } else {
            BeginRun::ActedBefore(acted)
        })
    }
}

#[async_trait::async_trait]
impl RunLog for PgRunLog {
    async fn begin(&self, run: NewRun) -> Result<BeginRun> {
        let mut tx = self.pool.begin().await?;
        let result = Self::begin_on(&mut tx, run).await?;
        if result != BeginRun::AlreadyRan {
            tx.commit().await?;
        }
        Ok(result)
    }

    async fn postpone(&self, run_id: Uuid, until: DateTime<Utc>) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        // The routine's row first, as every other writer of its runs.
        let action_id = sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action
            SET claimed = NULL, claim_token = NULL, postponed_until = $2, updated_at = now()
            WHERE claim_token = $1
              AND id = (SELECT action_id FROM scheduled_action_run
                        WHERE run_id = $1 AND finished_at IS NULL)
            RETURNING id
            "#,
            run_id,
            until,
        )
        .fetch_optional(&mut *tx)
        .await?
        .context("the run lost its routine")?;
        sqlx::query!("DELETE FROM scheduled_action_run WHERE run_id = $1", run_id)
            .execute(&mut *tx)
            .await?;
        // A run takes only events its routine's conditions hold for.
        sqlx::query!(
            r#"
            UPDATE scheduled_action_event_run
            SET state = 'pending', claim_token = NULL, started_at = NULL, deadline = NULL,
                finished_at = NULL, outcome = NULL, condition_met = TRUE
            WHERE action_id = $1 AND claim_token = $2
            "#,
            action_id,
            run_id,
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn finish(&self, run_id: Uuid, status: RunStatus, at: DateTime<Utc>) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let closed = sqlx::query!(
            r#"
            UPDATE scheduled_action_run
            SET status = $2, finished_at = $3, waiting_until = NULL, waiting_state = NULL
            WHERE run_id = $1 AND finished_at IS NULL
            RETURNING action_id, dry_run, dry_run_by_person, dry_run_definition
            "#,
            run_id,
            status.as_str(),
            at,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(closed) = closed else {
            return Ok(false);
        };
        let action_id = closed.action_id;
        if closed.dry_run {
            let tried_out = closed
                .dry_run_definition
                .filter(|_| status == RunStatus::Completed && closed.dry_run_by_person);
            if let Some(definition) = tried_out {
                lift_dry_run(&mut tx, action_id, &definition, at).await?;
            }
            tx.commit().await?;
            return Ok(false);
        }

        let stopped = match status {
            RunStatus::Completed => {
                sqlx::query!(
                    r#"
                    UPDATE scheduled_action SET consecutive_failures = 0
                    WHERE id = $1 AND consecutive_failures > 0
                    "#,
                    action_id,
                )
                .execute(&mut *tx)
                .await?;
                false
            }
            RunStatus::Failed => count_failure(&mut tx, action_id).await?,
            _ => false,
        };
        skip_missed(&mut tx, action_id, at).await?;
        tx.commit().await?;
        Ok(stopped)
    }

    async fn set_waiting(&self, run_id: Uuid, waiting: bool) -> Result<()> {
        let status = if waiting {
            RunStatus::WaitingForOwner
        } else {
            RunStatus::Running
        };
        sqlx::query!(
            "UPDATE scheduled_action_run SET status = $2 WHERE run_id = $1 AND finished_at IS NULL",
            run_id,
            status.as_str(),
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn is_dry_run(&self, run_id: Uuid) -> Result<bool> {
        let dry_run = sqlx::query_scalar!(
            "SELECT dry_run FROM scheduled_action_run WHERE run_id = $1",
            run_id,
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(dry_run.unwrap_or(false))
    }

    async fn is_bot_paused(&self, run_id: Uuid) -> Result<bool> {
        let paused = sqlx::query_scalar!(
            r#"
            SELECT $2 = ANY(routine.block_reasons) AS "paused!"
            FROM scheduled_action_run AS run
            JOIN scheduled_action AS routine ON routine.id = run.action_id
            WHERE run.run_id = $1
            "#,
            run_id,
            BlockReason::BotPaused.as_str(),
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(paused.unwrap_or(false))
    }

    async fn record_external_action(
        &self,
        run_id: Uuid,
        kind: &str,
        summary: &str,
    ) -> Result<(), RecordActionError> {
        let recorded = sqlx::query!(
            r#"
            INSERT INTO scheduled_action_run_external_action
                (id, action_id, run_key, kind, summary)
            SELECT $2, action_id, run_key, $3, $4
            FROM scheduled_action_run
            WHERE run_id = $1 AND finished_at IS NULL
            "#,
            run_id,
            generate_uuid_v7(),
            kind,
            // Postgres text can't hold one.
            summary.replace('\0', ""),
        )
        .execute(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;
        if recorded.rows_affected() == 0 {
            return Err(RecordActionError::NotRunning);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl DryRunRecords for PgRunLog {
    async fn latest(&self, routine: Uuid) -> Result<Option<StoredDryRun>> {
        let trial = sqlx::query!(
            r#"
            SELECT run_id, status, dry_run_by_person, dry_run_definition, started_at, finished_at
            FROM scheduled_action_run
            WHERE action_id = $1 AND dry_run
            ORDER BY started_at DESC
            LIMIT 1
            "#,
            routine,
        )
        .fetch_optional(&self.pool)
        .await?;
        trial
            .map(|trial| {
                Ok(StoredDryRun {
                    run_id: trial.run_id,
                    status: trial.status.parse().context("unknown run status")?,
                    by_person: trial.dry_run_by_person,
                    definition: trial.dry_run_definition.unwrap_or_default(),
                    started_at: trial.started_at,
                    finished_at: trial.finished_at,
                })
            })
            .transpose()
    }

    async fn tried_out(&self, routine: Uuid, definition: DefinitionDigest) -> Result<Option<Uuid>> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT run_id FROM scheduled_action_run
            WHERE action_id = $1 AND dry_run AND dry_run_by_person
              AND dry_run_definition = $2 AND status = 'completed'
            ORDER BY started_at DESC
            LIMIT 1
            "#,
            routine,
            definition.to_string(),
        )
        .fetch_optional(&self.pool)
        .await?)
    }
}

/// Let `action_id` be switched on: its owner tried out `definition`, unless it
/// does something else by now. A routine that is on starts from now, so
/// nothing it missed meanwhile is made up for.
async fn lift_dry_run(
    tx: &mut Transaction<'_, Postgres>,
    action_id: Uuid,
    definition: &str,
    now: DateTime<Utc>,
) -> Result<()> {
    let routine = sqlx::query!(
        r#"
        SELECT task, schedule, timezone, trigger_type, event_filters, trigger_config, next_run_at
        FROM scheduled_action
        WHERE id = $1 AND $2 = ANY(block_reasons)
        FOR UPDATE
        "#,
        action_id,
        BlockReason::AwaitingDryRun.as_str(),
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(routine) = routine else {
        return Ok(());
    };
    let trigger = stored_trigger(
        &routine.trigger_type,
        routine.schedule,
        routine.timezone,
        routine.event_filters,
        routine.trigger_config,
    )?;
    if DefinitionDigest::of(&routine.task, &trigger)?.to_string() != definition {
        return Ok(());
    }

    let mut next_run_at = routine.next_run_at;
    if next_run_at.is_some_and(|at| at <= now) {
        next_run_at = trigger.next_run_after(now);
    }
    sqlx::query!(
        r#"
        UPDATE scheduled_action
        SET block_reasons = array_remove(block_reasons, $2),
            next_run_at = $3,
            event_activated_at = CASE WHEN event_activated_at IS NOT NULL THEN $4::timestamptz END,
            updated_at = now()
        WHERE id = $1
        "#,
        action_id,
        BlockReason::AwaitingDryRun.as_str(),
        next_run_at,
        now,
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Add a failure to a bot's routine's count, stopping it at the limit.
/// Whether this one stopped it.
async fn count_failure(tx: &mut Transaction<'_, Postgres>, action_id: Uuid) -> Result<bool> {
    let failures = sqlx::query_scalar!(
        r#"
        UPDATE scheduled_action SET consecutive_failures = consecutive_failures + 1
        WHERE id = $1 AND bot_id IS NOT NULL
        RETURNING consecutive_failures
        "#,
        action_id,
    )
    .fetch_optional(&mut **tx)
    .await?;
    if failures.is_none_or(|failures| failures < FAILURES_BEFORE_STOP) {
        return Ok(false);
    }
    let stopped = sqlx::query!(
        r#"
        UPDATE scheduled_action
        SET block_reasons = array_append(block_reasons, $2)
        WHERE id = $1 AND NOT $2 = ANY(block_reasons)
        "#,
        action_id,
        BlockReason::Failures.as_str(),
    )
    .execute(&mut **tx)
    .await?;
    Ok(stopped.rows_affected() > 0)
}

/// Record the firings of a bot's routine that came due while its run was in
/// progress, and move it on to the first one after `now`.
async fn skip_missed(
    tx: &mut Transaction<'_, Postgres>,
    action_id: Uuid,
    now: DateTime<Utc>,
) -> Result<()> {
    let missed = sqlx::query!(
        r#"
        SELECT schedule, timezone, trigger_type, trigger_config, next_run_at AS "next_run_at!"
        FROM scheduled_action
        WHERE id = $1 AND bot_id IS NOT NULL AND next_run_at <= $2
        FOR UPDATE
        "#,
        action_id,
        now,
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(missed) = missed else {
        return Ok(());
    };
    let Some(trigger) = stored_schedule(
        &missed.trigger_type,
        missed.schedule,
        missed.timezone,
        missed.trigger_config,
    )?
    else {
        return Ok(());
    };

    let firings = std::iter::successors(Some(missed.next_run_at), |at| trigger.next_run_after(*at))
        .take_while(|at| *at <= now)
        .take(MAX_SKIPS_RECORDED);
    for at in firings {
        sqlx::query!(
            r#"
            INSERT INTO scheduled_action_run
                (run_id, action_id, run_key, status, started_at, finished_at)
            VALUES ($1, $2, $3, 'skipped', $4, $5)
            ON CONFLICT ON CONSTRAINT scheduled_action_run_key_unique DO NOTHING
            "#,
            generate_uuid_v7(),
            action_id,
            RunKey::Planned(at).to_string(),
            at,
            now,
        )
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE scheduled_action SET next_run_at = $2 WHERE id = $1",
        action_id,
        trigger.next_run_after(now),
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}
