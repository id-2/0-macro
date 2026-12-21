//! Routines' runs, in `scheduled_action_run`, and what each did outside Rox,
//! in `scheduled_action_run_external_action`.

use anyhow::Result;
use chrono::{DateTime, Utc};
use rox_uuid::{Uuid, generate_uuid_v7};
use sqlx::{PgPool, Postgres, Transaction};

use crate::pg_scheduled_action_repo::stored_schedule;
use scheduled_action_core::block_reasons::BlockReason;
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
}

#[async_trait::async_trait]
impl RunLog for PgRunLog {
    async fn begin(&self, run: NewRun) -> Result<BeginRun> {
        let key = run.key.to_string();
        let mut tx = self.pool.begin().await?;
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
        .execute(&mut *tx)
        .await?;
        let begun = sqlx::query_scalar!(
            r#"
            INSERT INTO scheduled_action_run (run_id, action_id, run_key, status, started_at)
            VALUES ($1, $2, $3, 'running', $4)
            ON CONFLICT ON CONSTRAINT scheduled_action_run_key_unique DO UPDATE
            SET run_id = EXCLUDED.run_id, status = 'running', started_at = EXCLUDED.started_at,
                reserved_micros = NULL
            WHERE scheduled_action_run.finished_at IS NULL
            RETURNING run_id
            "#,
            run.run_id,
            run.action_id,
            key,
            run.started_at,
        )
        .fetch_optional(&mut *tx)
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
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(if acted.is_empty() {
            BeginRun::Started
        } else {
            BeginRun::ActedBefore(acted)
        })
    }

    async fn finish(&self, run_id: Uuid, status: RunStatus, at: DateTime<Utc>) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let closed = sqlx::query_scalar!(
            r#"
            UPDATE scheduled_action_run SET status = $2, finished_at = $3
            WHERE run_id = $1 AND finished_at IS NULL
            RETURNING action_id
            "#,
            run_id,
            status.as_str(),
            at,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(action_id) = closed else {
            return Ok(false);
        };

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
