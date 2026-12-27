//! Limits and caps in `bot_daily_limit`, `bot_spend_cap` and
//! `bot_limit_notice`.

use ai_usage_core::BotSpendReader;
use chrono::{DateTime, NaiveDate, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::bot_limit::{
    BotCaps, BotCapsChange, BotLimitError, BotLimitStore, LimitNotice, LimitSizes,
};

#[cfg(test)]
pub(crate) mod test;

/// `NOTIFY` channel for a changed size, sent when the change commits. Whoever
/// stops and resumes automations listens and reads the sizes again.
pub const LIMIT_CHANGED_CHANNEL: &str = "bot_limit_changed";

/// Whom a size is set for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitScope {
    /// Everyone without a size of their own or their team's.
    Platform,
    /// A team's members without a size of their own.
    Team(Uuid),
    /// One user.
    User(RoxUserIdStr<'static>),
}

impl LimitScope {
    fn columns(&self) -> (Option<&str>, Option<Uuid>) {
        match self {
            Self::Platform => (None, None),
            Self::Team(team) => (None, Some(*team)),
            Self::User(user) => (Some(user.as_ref()), None),
        }
    }
}

/// The size set for exactly `scope`, locked until the transaction ends.
pub async fn lock_size(
    conn: &mut PgConnection,
    scope: &LimitScope,
) -> Result<Option<i64>, sqlx::Error> {
    let (user, team) = scope.columns();
    sqlx::query_scalar!(
        r#"
        SELECT limit_micros FROM bot_daily_limit
        WHERE user_id IS NOT DISTINCT FROM $1 AND team_id IS NOT DISTINCT FROM $2
        FOR UPDATE
        "#,
        user,
        team,
    )
    .fetch_optional(conn)
    .await
}

/// Set the size for `scope`, or remove it, by owner command `command_id`.
/// Only for a request an owner admin confirmed in person.
pub async fn store_size(
    conn: &mut PgConnection,
    scope: &LimitScope,
    limit_micros: Option<i64>,
    command_id: Uuid,
) -> Result<(), sqlx::Error> {
    let (user, team) = scope.columns();
    match limit_micros {
        Some(micros) => {
            sqlx::query!(
                r#"
                INSERT INTO bot_daily_limit
                    (user_id, team_id, limit_micros, updated_by_command_id)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT ON CONSTRAINT bot_daily_limit_scope_unique DO UPDATE
                SET limit_micros = EXCLUDED.limit_micros,
                    updated_by_command_id = EXCLUDED.updated_by_command_id,
                    updated_at = now()
                "#,
                user,
                team,
                micros,
                command_id,
            )
            .execute(&mut *conn)
            .await?;
        }
        None => {
            sqlx::query!(
                r#"
                DELETE FROM bot_daily_limit
                WHERE user_id IS NOT DISTINCT FROM $1 AND team_id IS NOT DISTINCT FROM $2
                "#,
                user,
                team,
            )
            .execute(&mut *conn)
            .await?;
        }
    }
    sqlx::query!("SELECT pg_notify($1, '')", LIMIT_CHANGED_CHANNEL)
        .execute(conn)
        .await?;
    Ok(())
}

/// Postgres-backed [`BotLimitStore`] that reads spend through `Spend`.
pub struct PgBotLimits<Spend> {
    pool: PgPool,
    spend: Spend,
}

impl<Spend> PgBotLimits<Spend> {
    /// Keep limits in `pool`. `pool` must be the primary: a run is admitted on
    /// what was spent a moment ago.
    pub fn new(pool: PgPool, spend: Spend) -> Self {
        Self { pool, spend }
    }
}

fn unavailable<E: std::error::Error + Send + Sync + 'static>(error: E) -> BotLimitError {
    BotLimitError::Internal(rootcause::Report::new(error).into_dynamic())
}

#[async_trait::async_trait]
impl<Spend: BotSpendReader> BotLimitStore for PgBotLimits<Spend> {
    async fn sizes(&self, user: &RoxUserIdStr<'static>) -> Result<LimitSizes, BotLimitError> {
        let row = sqlx::query!(
            r#"
            SELECT (SELECT limit_micros FROM bot_daily_limit WHERE user_id = $1) AS of_user,
                   (SELECT size.limit_micros
                    FROM team_user AS member
                    JOIN bot_daily_limit AS size ON size.team_id = member.team_id
                    WHERE member.user_id = $1) AS of_team,
                   (SELECT limit_micros FROM bot_daily_limit
                    WHERE user_id IS NULL AND team_id IS NULL) AS of_platform,
                   (SELECT size.limit_micros
                    FROM team_user AS member
                    JOIN bot_team_limit AS size
                        ON size.team_id = member.team_id
                        AND (size.user_id = member.user_id OR size.user_id IS NULL)
                    WHERE member.user_id = $1
                    ORDER BY size.user_id NULLS LAST
                    LIMIT 1) AS by_team_admins
            "#,
            user.as_ref(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(LimitSizes {
            user: row.of_user,
            team: row.of_team,
            platform: row.of_platform,
            by_team_admins: row.by_team_admins,
        })
    }

    async fn caps(
        &self,
        user: &RoxUserIdStr<'static>,
    ) -> Result<Vec<(Uuid, BotCaps)>, BotLimitError> {
        let rows = sqlx::query!(
            r#"
            SELECT bot.id, cap.daily_cap_micros AS "daily_cap_micros?",
                   cap.run_cap_micros AS "run_cap_micros?"
            FROM bots AS bot
            LEFT JOIN bot_spend_cap AS cap ON cap.bot_id = bot.id
            WHERE bot.owner_user_id = $1 AND bot.personal AND bot.deleted_at IS NULL
            ORDER BY bot.id
            "#,
            user.as_ref(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let caps = BotCaps {
                    daily_micros: row.daily_cap_micros,
                    run_micros: row.run_cap_micros,
                };
                (row.id, caps)
            })
            .collect())
    }

    async fn spent_by_bot(
        &self,
        user: &RoxUserIdStr<'static>,
        since: DateTime<Utc>,
    ) -> Result<Vec<(Option<Uuid>, i64)>, BotLimitError> {
        let spent = self
            .spend
            .background_by_bot(user, since)
            .await
            .map_err(unavailable)?;
        Ok(spent
            .into_iter()
            .map(|bot| (bot.bot_id, bot.cost_micros))
            .collect())
    }

    async fn spent_by_runs(&self, runs: &[Uuid]) -> Result<Vec<(Uuid, i64)>, BotLimitError> {
        let spent = self.spend.run_costs(runs).await.map_err(unavailable)?;
        Ok(spent
            .into_iter()
            .map(|run| (run.run_id, run.cost_micros))
            .collect())
    }

    async fn set_caps(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: Uuid,
        change: BotCapsChange,
    ) -> Result<bool, BotLimitError> {
        // The bot's row is what proves whose it is, in the same statement.
        let set = sqlx::query!(
            r#"
            INSERT INTO bot_spend_cap AS cap (bot_id, daily_cap_micros, run_cap_micros)
            SELECT bot.id, $4, $6
            FROM bots AS bot
            WHERE bot.id = $1 AND bot.owner_user_id = $2
              AND bot.personal AND bot.deleted_at IS NULL
            ON CONFLICT (bot_id) DO UPDATE
            SET daily_cap_micros = CASE WHEN $3 THEN $4 ELSE cap.daily_cap_micros END,
                run_cap_micros = CASE WHEN $5 THEN $6 ELSE cap.run_cap_micros END,
                updated_at = now()
            "#,
            bot_id,
            user.as_ref(),
            change.daily_cap_micros.is_some(),
            change.daily_cap_micros.flatten(),
            change.run_cap_micros.is_some(),
            change.run_cap_micros.flatten(),
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(set.rows_affected() > 0)
    }

    async fn claim_notice(
        &self,
        user: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<bool, BotLimitError> {
        let kind: &str = notice.into();
        let claimed = sqlx::query!(
            r#"
            INSERT INTO bot_limit_notice (user_id, day, kind) VALUES ($1, $2, $3)
            ON CONFLICT (user_id, day, kind) DO NOTHING
            "#,
            user.as_ref(),
            day,
            kind,
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?
        .rows_affected()
            > 0;
        if claimed {
            // Earlier days have nothing left to say.
            sqlx::query!(
                "DELETE FROM bot_limit_notice WHERE user_id = $1 AND day < $2",
                user.as_ref(),
                day,
            )
            .execute(&self.pool)
            .await
            .map_err(unavailable)?;
        }
        Ok(claimed)
    }

    async fn release_notice(
        &self,
        user: &RoxUserIdStr<'static>,
        day: NaiveDate,
        notice: LimitNotice,
    ) -> Result<(), BotLimitError> {
        let kind: &str = notice.into();
        sqlx::query!(
            "DELETE FROM bot_limit_notice WHERE user_id = $1 AND day = $2 AND kind = $3",
            user.as_ref(),
            day,
            kind,
        )
        .execute(&self.pool)
        .await
        .map_err(unavailable)?;
        Ok(())
    }
}
