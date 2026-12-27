//! Sums what a user's bots spent from `ai_usage`. Every read runs under a
//! statement timeout: its cost grows with the bots' calls in the window.

use std::collections::BTreeMap;

use ai_usage_core::{
    AutomationSpend, BotCost, BotDaySpend, BotSpend, BotSpendReader, FallbackTokenRates, Result,
    RunCost, SpendWindow, UsageError,
};
use chrono::{DateTime, NaiveDate, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::{PgPool, Postgres, Transaction};

#[cfg(test)]
mod test;

/// Postgres-backed [`BotSpendReader`].
#[derive(Clone)]
pub struct PgBotSpend {
    pool: PgPool,
    fallback: FallbackTokenRates,
}

impl PgBotSpend {
    /// Read over `pool`, pricing calls recorded without a price at `fallback`.
    pub fn new(pool: PgPool, fallback: FallbackTokenRates) -> Self {
        Self { pool, fallback }
    }

    async fn begin(&self) -> Result<Transaction<'static, Postgres>> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query!("SET LOCAL statement_timeout = '10s'")
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        Ok(tx)
    }
}

/// The summed fields every row carries.
macro_rules! spend {
    ($row:expr) => {
        BotSpend {
            calls: $row.calls,
            cost_micros: $row.cost_micros,
            input_tokens: $row.input_tokens,
            output_tokens: $row.output_tokens,
            cache_read_tokens: $row.cache_read_tokens,
            cache_write_tokens: $row.cache_write_tokens,
        }
    };
}

impl BotSpendReader for PgBotSpend {
    #[tracing::instrument(skip_all, err)]
    async fn background_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        since: DateTime<Utc>,
    ) -> Result<BotSpend> {
        let mut tx = self.begin().await?;
        // The feature is written out so the partial index on it serves this.
        let row = sqlx::query!(
            r#"
            SELECT COUNT(*) AS "calls!",
                   ROUND(COALESCE(SUM(usd), 0) * 1000000)::bigint AS "cost_micros!",
                   COALESCE(SUM(input_tokens), 0)::bigint AS "input_tokens!",
                   COALESCE(SUM(output_tokens), 0)::bigint AS "output_tokens!",
                   COALESCE(SUM(cache_read_input_tokens), 0)::bigint AS "cache_read_tokens!",
                   COALESCE(SUM(cache_write_input_tokens), 0)::bigint AS "cache_write_tokens!"
            FROM (
                SELECT input_tokens, output_tokens,
                       cache_read_input_tokens, cache_write_input_tokens,
                       COALESCE(total::float8,
                           input_tokens::float8 / 1000000.0 * $3::float8
                           + output_tokens::float8 / 1000000.0 * $4::float8
                           + cache_read_input_tokens::float8 / 1000000.0 * $5::float8
                           + cache_write_input_tokens::float8 / 1000000.0 * $6::float8) AS usd
                FROM ai_usage
                WHERE user_id = $1 AND created_at >= $2
                  AND feature = 'bot_background' AND agent_api_key_id IS NULL
            ) AS calls
            "#,
            owner.as_ref(),
            since,
            self.fallback.input,
            self.fallback.output,
            self.fallback.cache_read,
            self.fallback.cache_write,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;

        Ok(spend!(row))
    }

    #[tracing::instrument(skip_all, err)]
    async fn background_by_bot(
        &self,
        owner: &RoxUserIdStr<'_>,
        since: DateTime<Utc>,
    ) -> Result<Vec<BotCost>> {
        let mut tx = self.begin().await?;
        // The feature is written out so the partial index on it serves this.
        let rows = sqlx::query_as!(
            BotCost,
            r#"
            SELECT bot_id,
                   ROUND(COALESCE(SUM(COALESCE(total::float8,
                       input_tokens::float8 / 1000000.0 * $3::float8
                       + output_tokens::float8 / 1000000.0 * $4::float8
                       + cache_read_input_tokens::float8 / 1000000.0 * $5::float8
                       + cache_write_input_tokens::float8 / 1000000.0 * $6::float8
                   )), 0) * 1000000)::bigint AS "cost_micros!"
            FROM ai_usage
            WHERE user_id = $1 AND created_at >= $2
              AND feature = 'bot_background' AND agent_api_key_id IS NULL
            GROUP BY bot_id
            "#,
            owner.as_ref(),
            since,
            self.fallback.input,
            self.fallback.output,
            self.fallback.cache_read,
            self.fallback.cache_write,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(rows)
    }

    #[tracing::instrument(skip_all, err)]
    async fn run_costs(&self, runs: &[Uuid]) -> Result<Vec<RunCost>> {
        if runs.is_empty() {
            return Ok(Vec::new());
        }
        let mut tx = self.begin().await?;
        let rows = sqlx::query_as!(
            RunCost,
            r#"
            SELECT routine_run_id AS "run_id!",
                   ROUND(COALESCE(SUM(COALESCE(total::float8,
                       input_tokens::float8 / 1000000.0 * $2::float8
                       + output_tokens::float8 / 1000000.0 * $3::float8
                       + cache_read_input_tokens::float8 / 1000000.0 * $4::float8
                       + cache_write_input_tokens::float8 / 1000000.0 * $5::float8
                   )), 0) * 1000000)::bigint AS "cost_micros!"
            FROM ai_usage
            WHERE routine_run_id = ANY($1)
              AND feature = 'bot_background' AND agent_api_key_id IS NULL
            GROUP BY routine_run_id
            "#,
            runs,
            self.fallback.input,
            self.fallback.output,
            self.fallback.cache_read,
            self.fallback.cache_write,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(rows)
    }

    #[tracing::instrument(skip_all, err)]
    async fn daily_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> Result<Vec<BotDaySpend>> {
        let mut tx = self.begin().await?;
        let rows = sqlx::query!(
            r#"
            SELECT day AS "day!", background AS "background!",
                   COUNT(*) AS "calls!",
                   ROUND(COALESCE(SUM(usd), 0) * 1000000)::bigint AS "cost_micros!",
                   COALESCE(SUM(input_tokens), 0)::bigint AS "input_tokens!",
                   COALESCE(SUM(output_tokens), 0)::bigint AS "output_tokens!",
                   COALESCE(SUM(cache_read_input_tokens), 0)::bigint AS "cache_read_tokens!",
                   COALESCE(SUM(cache_write_input_tokens), 0)::bigint AS "cache_write_tokens!"
            FROM (
                SELECT (created_at AT TIME ZONE 'UTC')::date AS day,
                       feature = 'bot_background' AS background,
                       input_tokens, output_tokens,
                       cache_read_input_tokens, cache_write_input_tokens,
                       COALESCE(total::float8,
                           input_tokens::float8 / 1000000.0 * $5::float8
                           + output_tokens::float8 / 1000000.0 * $6::float8
                           + cache_read_input_tokens::float8 / 1000000.0 * $7::float8
                           + cache_write_input_tokens::float8 / 1000000.0 * $8::float8) AS usd
                FROM ai_usage
                WHERE bot_id = $1 AND user_id = $2
                  AND created_at >= $3 AND created_at < $4
                  AND agent_api_key_id IS NULL
            ) AS calls
            GROUP BY day, background
            "#,
            bot_id,
            owner.as_ref(),
            window.from,
            window.until,
            self.fallback.input,
            self.fallback.output,
            self.fallback.cache_read,
            self.fallback.cache_write,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;

        let mut days: BTreeMap<NaiveDate, BotDaySpend> = BTreeMap::new();
        for row in rows {
            let day = days.entry(row.day).or_insert(BotDaySpend {
                day: row.day,
                background: BotSpend::default(),
                conversation: BotSpend::default(),
            });
            if row.background {
                day.background = spend!(row);
            } else {
                day.conversation = spend!(row);
            }
        }
        Ok(days.into_values().collect())
    }

    #[tracing::instrument(skip_all, err)]
    async fn automation_spend(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot_id: Uuid,
        window: SpendWindow,
    ) -> Result<Vec<AutomationSpend>> {
        let mut tx = self.begin().await?;
        let rows = sqlx::query!(
            r#"
            SELECT routine_root_id AS "automation_id!",
                   COUNT(DISTINCT routine_run_id) AS "runs!",
                   COUNT(*) AS "calls!",
                   ROUND(COALESCE(SUM(usd), 0) * 1000000)::bigint AS "cost_micros!",
                   COALESCE(SUM(input_tokens), 0)::bigint AS "input_tokens!",
                   COALESCE(SUM(output_tokens), 0)::bigint AS "output_tokens!",
                   COALESCE(SUM(cache_read_input_tokens), 0)::bigint AS "cache_read_tokens!",
                   COALESCE(SUM(cache_write_input_tokens), 0)::bigint AS "cache_write_tokens!"
            FROM (
                SELECT routine_root_id, routine_run_id,
                       input_tokens, output_tokens,
                       cache_read_input_tokens, cache_write_input_tokens,
                       COALESCE(total::float8,
                           input_tokens::float8 / 1000000.0 * $5::float8
                           + output_tokens::float8 / 1000000.0 * $6::float8
                           + cache_read_input_tokens::float8 / 1000000.0 * $7::float8
                           + cache_write_input_tokens::float8 / 1000000.0 * $8::float8) AS usd
                FROM ai_usage
                WHERE bot_id = $1 AND user_id = $2
                  AND created_at >= $3 AND created_at < $4
                  AND feature = 'bot_background' AND routine_root_id IS NOT NULL
                  AND agent_api_key_id IS NULL
            ) AS calls
            GROUP BY routine_root_id
            ORDER BY SUM(usd) DESC NULLS LAST, routine_root_id
            "#,
            bot_id,
            owner.as_ref(),
            window.from,
            window.until,
            self.fallback.input,
            self.fallback.output,
            self.fallback.cache_read,
            self.fallback.cache_write,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;

        Ok(rows
            .into_iter()
            .map(|row| AutomationSpend {
                automation_id: row.automation_id,
                runs: row.runs,
                spend: spend!(row),
            })
            .collect())
    }
}

fn db_error(error: sqlx::Error) -> UsageError {
    UsageError::Db(rootcause::report!(error).into_dynamic())
}
