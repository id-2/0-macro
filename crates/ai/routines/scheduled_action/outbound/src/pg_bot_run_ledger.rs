//! Bots' runs and routines as their owner's daily limit needs them, in
//! `scheduled_action_run` and `scheduled_action`, and the notice that an owner
//! admin changed a limit.

use std::sync::Arc;
use std::time::Duration;

use ai_admission::bot_limit::{BotLimitError, BotLimits, LimitDay, LimitNotice};
use ai_admission::bot_runs::{AdmittedRuns, BotRunAdmission};
use ai_admission::pg_bot_limits::{LIMIT_CHANGED_CHANNEL, PgBotLimits};
use ai_billing_core::AiAdmissionService;
use anyhow::{Context, Result};
use bot_id::BotId;
use chrono::Utc;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::postgres::PgListener;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::pg_bot_routines::PgBotRoutines;
use crate::pg_scheduled_action_repo::stored_bot;
use scheduled_action_core::block_reasons::{BlockReason, BotRoutine, RoutinePriority};
use scheduled_action_core::bot_limits::{
    AdmittedRun, AskingRun, BotLimitKeeper, BotLimitNotices, BotRunLedger, LimitedRoutine,
    LockedRun,
};
use scheduled_action_core::models::MAX_ACTION_TIME;

#[cfg(test)]
mod test;

/// How long a failed listener waits before connecting again.
const RECONNECT_DELAY: Duration = Duration::from_secs(1);

/// Postgres-backed [`BotRunLedger`]. A repeat of a firing whose attempt died is
/// a new run to admit: `PgRunLog` forgets what was set aside for the old one.
#[derive(Clone)]
pub struct PgBotRunLedger {
    pool: PgPool,
}

impl PgBotRunLedger {
    /// Read and admit runs in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// A run to admit, under a transaction that holds its owner's lock.
struct PgLockedRun {
    tx: Transaction<'static, Postgres>,
    run: AskingRun,
}

#[async_trait::async_trait]
impl LockedRun for PgLockedRun {
    fn run(&self) -> &AskingRun {
        &self.run
    }

    async fn admit(mut self: Box<Self>, micros: i64) -> Result<()> {
        let admitted = sqlx::query!(
            r#"
            UPDATE scheduled_action_run SET reserved_micros = $2
            WHERE run_id = $1 AND finished_at IS NULL
            "#,
            self.run.run_id,
            micros,
        )
        .execute(&mut *self.tx)
        .await?;
        anyhow::ensure!(
            admitted.rows_affected() == 1,
            "the run ended before it was admitted"
        );
        self.tx.commit().await?;
        Ok(())
    }
}

/// A browser to admit, under the same lock.
struct PgLockedBrowser {
    tx: Transaction<'static, Postgres>,
    run: AskingRun,
}

#[async_trait::async_trait]
impl LockedRun for PgLockedBrowser {
    fn run(&self) -> &AskingRun {
        &self.run
    }

    async fn admit(mut self: Box<Self>, micros: i64) -> Result<()> {
        let admitted = sqlx::query!(
            r#"
            UPDATE bot_browser_sessions SET reserved_micros = $2
            WHERE id = $1 AND finished_at IS NULL
            "#,
            self.run.run_id,
            micros,
        )
        .execute(&mut *self.tx)
        .await?;
        anyhow::ensure!(
            admitted.rows_affected() == 1,
            "the browser was closed before it was admitted"
        );
        self.tx.commit().await?;
        Ok(())
    }
}

/// What `owner`'s bots may still spend besides `asking`: their runs, and the
/// browsers that no working run pays for.
async fn reserved_by_others(
    db: &mut PgConnection,
    owner: &str,
    asking: Uuid,
) -> Result<Vec<AdmittedRun>> {
    let working_since = Utc::now() - MAX_ACTION_TIME;
    // A run left open by a process that died spends nothing once its time
    // is over, and one that waits for its owner spends nothing now.
    let runs = sqlx::query!(
        r#"
        SELECT run.run_id, run.reserved_micros AS "reserved_micros!",
               routine.bot_id AS "bot_id!"
        FROM scheduled_action AS routine
        JOIN scheduled_action_run AS run
            ON run.action_id = routine.id AND run.finished_at IS NULL
        WHERE routine.owner = $1 AND routine.bot_id IS NOT NULL
          AND run.run_id <> $2 AND run.reserved_micros IS NOT NULL
          AND run.waiting_until IS NULL
          AND COALESCE(run.resumed_at, run.started_at) > $3
        "#,
        owner,
        asking,
        working_since,
    )
    .fetch_all(&mut *db)
    .await?;
    // A browser's recorded time is in the day's total already. While the run
    // that opened it works, the browser is within what that run was given.
    let browsers = sqlx::query!(
        r#"
        SELECT browser.id, browser.bot_id,
               browser.reserved_micros - browser.charged_micros AS "left!"
        FROM bot_browser_sessions AS browser
        WHERE browser.user_id = $1 AND browser.finished_at IS NULL AND browser.id <> $2
          AND browser.reserved_micros > browser.charged_micros
          AND NOT EXISTS (
              SELECT 1 FROM scheduled_action_run AS run
              WHERE run.run_id = browser.run_id AND run.finished_at IS NULL
                AND run.waiting_until IS NULL
                AND COALESCE(run.resumed_at, run.started_at) > $3
          )
        "#,
        owner,
        asking,
        working_since,
    )
    .fetch_all(&mut *db)
    .await?;

    let runs = runs.into_iter().map(|run| AdmittedRun {
        run_id: run.run_id,
        bot_id: BotId::new_from_uuid(run.bot_id),
        reserved_micros: run.reserved_micros,
    });
    let browsers = browsers.into_iter().map(|browser| AdmittedRun {
        run_id: browser.id,
        bot_id: BotId::new_from_uuid(browser.bot_id),
        reserved_micros: browser.left,
    });
    Ok(runs.chain(browsers).collect())
}

fn owner_id(owner: String) -> Result<RoxUserIdStr<'static>> {
    RoxUserIdStr::try_from(owner).context("a bot's routine has an owner who isn't a user")
}

fn priority(stored: &str) -> Result<RoutinePriority> {
    stored.parse().context("unknown routine priority")
}

#[async_trait::async_trait]
impl BotRunLedger for PgBotRunLedger {
    async fn lock(&self, routine: Uuid) -> Result<Option<Box<dyn LockedRun>>> {
        let mut tx = self.pool.begin().await?;
        sqlx::query!("SET LOCAL lock_timeout = '10s'")
            .execute(&mut *tx)
            .await?;
        // One owner's runs are admitted one at a time, on every instance.
        sqlx::query!(
            r#"
            SELECT 1 AS locked
            FROM pg_advisory_xact_lock(
                hashtextextended('bot_daily_limit:' || (
                    SELECT owner FROM scheduled_action WHERE id = $1
                ), 0)
            )
            "#,
            routine,
        )
        .fetch_one(&mut *tx)
        .await?;

        let asking = sqlx::query!(
            r#"
            SELECT run.run_id, run.reserved_micros, routine.owner,
                   routine.bot_id AS "bot_id!", routine.bot_priority
            FROM scheduled_action AS routine
            JOIN scheduled_action_run AS run
                ON run.action_id = routine.id AND run.finished_at IS NULL
            JOIN bots AS bot
                ON bot.id = routine.bot_id AND bot.owner_user_id = routine.owner
                AND bot.personal AND bot.deleted_at IS NULL
            WHERE routine.id = $1
            "#,
            routine,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(asking) = asking else {
            return Ok(None);
        };

        let run = AskingRun {
            run_id: asking.run_id,
            others: reserved_by_others(&mut tx, &asking.owner, asking.run_id).await?,
            owner: owner_id(asking.owner)?,
            bot_id: BotId::new_from_uuid(asking.bot_id),
            priority: priority(&asking.bot_priority)?,
            reserved_micros: asking.reserved_micros,
            run_browsers_micros: 0,
        };
        Ok(Some(Box::new(PgLockedRun { tx, run })))
    }

    async fn lock_browser(&self, browser: Uuid) -> Result<Option<Box<dyn LockedRun>>> {
        let mut tx = self.pool.begin().await?;
        sqlx::query!("SET LOCAL lock_timeout = '10s'")
            .execute(&mut *tx)
            .await?;
        // The lock runs are admitted under.
        sqlx::query!(
            r#"
            SELECT 1 AS locked
            FROM pg_advisory_xact_lock(
                hashtextextended('bot_daily_limit:' || (
                    SELECT user_id FROM bot_browser_sessions WHERE id = $1
                ), 0)
            )
            "#,
            browser,
        )
        .fetch_one(&mut *tx)
        .await?;

        let asking = sqlx::query!(
            r#"
            SELECT browser.user_id, browser.bot_id, browser.reserved_micros,
                   (
                       SELECT COALESCE(
                           SUM(GREATEST(other.reserved_micros - other.charged_micros, 0)), 0
                       )::bigint
                       FROM bot_browser_sessions AS other
                       WHERE other.run_id = browser.run_id AND other.user_id = browser.user_id
                         AND other.id <> browser.id AND other.finished_at IS NULL
                   ) AS "run_browsers_micros!"
            FROM bot_browser_sessions AS browser
            JOIN bots AS bot
                ON bot.id = browser.bot_id AND bot.owner_user_id = browser.user_id
                AND bot.personal AND bot.deleted_at IS NULL
            WHERE browser.id = $1 AND browser.finished_at IS NULL
            "#,
            browser,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(asking) = asking else {
            return Ok(None);
        };

        let run = AskingRun {
            run_id: browser,
            others: reserved_by_others(&mut tx, &asking.user_id, browser).await?,
            owner: owner_id(asking.user_id)?,
            bot_id: BotId::new_from_uuid(asking.bot_id),
            // Whoever opens one is at work already.
            priority: RoutinePriority::Important,
            reserved_micros: asking.reserved_micros,
            run_browsers_micros: asking.run_browsers_micros,
        };
        Ok(Some(Box::new(PgLockedBrowser { tx, run })))
    }

    async fn reserved(&self, run: Uuid) -> Result<Option<i64>> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT reserved_micros FROM scheduled_action_run
            WHERE run_id = $1 AND finished_at IS NULL AND waiting_until IS NULL
            "#,
            run,
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten())
    }

    async fn bot_routine(&self, id: Uuid) -> Result<Option<(RoxUserIdStr<'static>, BotRoutine)>> {
        let row = sqlx::query!(
            r#"
            SELECT owner, bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action WHERE id = $1 AND bot_id IS NOT NULL
            "#,
            id,
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bot = stored_bot(
            row.bot_id,
            &row.bot_priority,
            row.bot_quiet,
            &row.block_reasons,
        )?;
        let owner = owner_id(row.owner)?;
        Ok(bot.map(|bot| (owner, bot)))
    }

    async fn routines(&self, owner: &RoxUserIdStr<'static>) -> Result<Vec<LimitedRoutine>> {
        let rows = sqlx::query!(
            r#"
            SELECT id, name, enabled, bot_id, bot_priority, bot_quiet, block_reasons
            FROM scheduled_action WHERE owner = $1 AND bot_id IS NOT NULL
            ORDER BY name, id
            "#,
            owner.as_ref(),
        )
        .fetch_all(&self.pool)
        .await?;
        let mut routines = Vec::with_capacity(rows.len());
        for row in rows {
            let bot = stored_bot(
                row.bot_id,
                &row.bot_priority,
                row.bot_quiet,
                &row.block_reasons,
            )?;
            routines.extend(bot.map(|bot| LimitedRoutine {
                id: row.id,
                name: row.name,
                enabled: row.enabled,
                bot,
            }));
        }
        Ok(routines)
    }

    async fn completed_runs(
        &self,
        owner: &RoxUserIdStr<'static>,
        routine: Uuid,
        limit: u16,
    ) -> Result<Vec<Uuid>> {
        Ok(sqlx::query_scalar!(
            r#"
            SELECT run.run_id
            FROM scheduled_action_run AS run
            JOIN scheduled_action AS routine ON routine.id = run.action_id
            WHERE routine.id = $1 AND routine.owner = $2 AND routine.bot_id IS NOT NULL
              AND run.status = 'completed'
            ORDER BY run.started_at DESC
            LIMIT $3
            "#,
            routine,
            owner.as_ref(),
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn owners(&self, only_stopped: bool) -> Result<Vec<RoxUserIdStr<'static>>> {
        let limits = [
            BlockReason::DailyLimit.as_str().to_owned(),
            BlockReason::BotCap.as_str().to_owned(),
        ];
        let owners = sqlx::query_scalar!(
            r#"
            SELECT DISTINCT owner FROM scheduled_action
            WHERE bot_id IS NOT NULL
              AND CASE WHEN $1 THEN block_reasons && $2 ELSE enabled END
            "#,
            only_stopped,
            &limits,
        )
        .fetch_all(&self.pool)
        .await?;
        owners.into_iter().map(owner_id).collect()
    }
}

#[async_trait::async_trait]
impl AdmittedRuns for PgBotRunLedger {
    async fn is_admitted(&self, run: Uuid) -> Result<bool, BotLimitError> {
        let reserved = self.reserved(run).await.map_err(|error| {
            BotLimitError::Internal(rootcause::report!("{error:#}").into_dynamic())
        })?;
        Ok(reserved.is_some())
    }
}

/// AI admission for a host of agent sessions: `allowance`, except for the
/// background runs of personal bots, which their owners' daily limits admitted.
pub fn admission_with_bot_runs(
    pool: PgPool,
    allowance: Arc<dyn AiAdmissionService>,
) -> Arc<dyn AiAdmissionService> {
    let ledger = Arc::new(PgBotRunLedger::new(pool));
    Arc::new(BotRunAdmission::new(allowance, ledger))
}

/// Owners' daily limits for their bots, read against recorded usage at the
/// prices billing uses.
pub fn bot_limits(pool: &PgPool) -> BotLimits {
    let prices = ai_billing_core::FALLBACK_TOKEN_PRICES;
    let spend = ai_usage_outbound::PgBotSpend::new(
        pool.clone(),
        ai_usage_core::FallbackTokenRates {
            input: prices.input,
            output: prices.output,
            cache_read: prices.cache_read,
            cache_write: prices.cache_write,
        },
    );
    BotLimits::new(Arc::new(PgBotLimits::new(pool.clone(), spend)))
}

/// For a host that only admits runs: admitting one tells its owner nothing.
struct NoNotices;

#[async_trait::async_trait]
impl BotLimitNotices for NoNotices {
    async fn send(
        &self,
        _: &RoxUserIdStr<'static>,
        _: LimitNotice,
        _: &LimitDay,
        _: &[LimitedRoutine],
    ) -> Result<()> {
        anyhow::bail!("only the service that runs routines tells owners about their limits")
    }
}

/// Admits the paid calls of bots' runs, and bots' browsers, in a host that
/// doesn't run routines.
pub fn run_admission(pool: PgPool) -> Arc<BotLimitKeeper> {
    Arc::new(BotLimitKeeper::new(
        bot_limits(&pool),
        Arc::new(PgBotRunLedger::new(pool.clone())),
        Arc::new(PgBotRoutines::new(pool)),
        Arc::new(NoNotices),
    ))
}

/// Review every owner's limit each time an owner admin changes one, on a task
/// `tracker` tracks, until `shutdown`. A change made while the connection is
/// down is caught when it is back.
pub fn listen_for_limit_changes(
    pool: PgPool,
    limits: Arc<BotLimitKeeper>,
    tracker: &TaskTracker,
    shutdown: CancellationToken,
) {
    tracker.spawn(async move {
        loop {
            tokio::select! {
                biased;
                () = shutdown.cancelled() => return,
                Err(error) = relay(&pool, &limits) => {
                    tracing::warn!(%error, "bot limit listener failed; reconnecting");
                }
            }
            tokio::select! {
                biased;
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(RECONNECT_DELAY) => {}
            }
        }
    });
}

/// Review at once, for what was missed, and then after each change until the
/// connection fails.
async fn relay(pool: &PgPool, limits: &BotLimitKeeper) -> Result<(), sqlx::Error> {
    let mut listener = PgListener::connect_with(pool).await?;
    listener.listen(LIMIT_CHANGED_CHANNEL).await?;
    loop {
        // Its span records a failure; the next review covers it.
        let _ = limits.review_owners(false).await;
        listener.recv().await?;
    }
}
