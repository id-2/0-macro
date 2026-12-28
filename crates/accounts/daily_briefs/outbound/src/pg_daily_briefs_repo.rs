//! PostgreSQL implementation of the [`DailyBriefsRepo`] port, on
//! `daily_brief_settings`.

#[cfg(test)]
mod test;

use chrono::NaiveDate;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;

use daily_briefs_core::models::{DailyBriefSettings, DailyBriefState};
use daily_briefs_core::ports::DailyBriefsRepo;

/// PostgreSQL-backed daily briefs repository.
#[derive(Clone)]
pub struct PgDailyBriefsRepo {
    pool: PgPool,
}

impl PgDailyBriefsRepo {
    /// Create a repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl DailyBriefsRepo for PgDailyBriefsRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all)]
    async fn state(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Option<DailyBriefState>, Self::Err> {
        let row = sqlx::query!(
            r#"
            SELECT enabled, show_at, hidden_sources, last_shown_on
            FROM daily_brief_settings
            WHERE user_id = $1
            "#,
            user_id.as_ref(),
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|row| DailyBriefState {
            settings: DailyBriefSettings {
                enabled: row.enabled,
                show_at: row.show_at,
                hidden_sources: row.hidden_sources,
            },
            last_shown_on: row.last_shown_on,
        }))
    }

    #[tracing::instrument(err, skip_all)]
    async fn save(
        &self,
        user_id: &RoxUserIdStr<'_>,
        settings: &DailyBriefSettings,
    ) -> Result<(), Self::Err> {
        sqlx::query!(
            r#"
            INSERT INTO daily_brief_settings (user_id, enabled, show_at, hidden_sources)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (user_id) DO UPDATE SET
                enabled = EXCLUDED.enabled,
                show_at = EXCLUDED.show_at,
                hidden_sources = EXCLUDED.hidden_sources,
                updated_at = now()
            "#,
            user_id.as_ref(),
            settings.enabled,
            settings.show_at,
            &settings.hidden_sources,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    #[tracing::instrument(err, skip_all)]
    async fn claim_day(
        &self,
        user_id: &RoxUserIdStr<'_>,
        day: NaiveDate,
    ) -> Result<bool, Self::Err> {
        // The row lock of the upsert orders callers, so exactly one of them
        // moves the day forward. A new row takes the column defaults, which
        // are the settings of a person who chose nothing. A client that still
        // has old settings can't open the brief of a person who switched it off.
        let claimed = sqlx::query!(
            r#"
            INSERT INTO daily_brief_settings (user_id, last_shown_on)
            VALUES ($1, $2)
            ON CONFLICT (user_id) DO UPDATE SET last_shown_on = EXCLUDED.last_shown_on
            WHERE daily_brief_settings.enabled
                AND (
                    daily_brief_settings.last_shown_on IS NULL
                    OR daily_brief_settings.last_shown_on < EXCLUDED.last_shown_on
                )
            "#,
            user_id.as_ref(),
            day,
        )
        .execute(&self.pool)
        .await?;

        Ok(claimed.rows_affected() == 1)
    }
}
