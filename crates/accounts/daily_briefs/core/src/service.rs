//! Daily briefs service implementation.

#[cfg(test)]
mod test;

use chrono::{NaiveDate, Utc};
use rox_user_id::user_id::RoxUserIdStr;

use crate::models::{DailyBriefError, DailyBriefSettings, DailyBriefState};
use crate::ports::{DailyBriefsRepo, DailyBriefsService};

/// Concrete daily briefs service backed by a [DailyBriefsRepo].
#[derive(Debug, Clone)]
pub struct DailyBriefsServiceImpl<R> {
    repo: R,
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> DailyBriefError {
    DailyBriefError::Internal(rootcause::Report::new(error).into_dynamic())
}

impl<R: DailyBriefsRepo> DailyBriefsServiceImpl<R> {
    /// Create a daily briefs service backed by the provided repository.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }
}

impl<R: DailyBriefsRepo> DailyBriefsService for DailyBriefsServiceImpl<R> {
    #[tracing::instrument(err, skip_all)]
    async fn state(&self, user_id: &RoxUserIdStr<'_>) -> Result<DailyBriefState, DailyBriefError> {
        let stored = self.repo.state(user_id).await.map_err(internal)?;

        Ok(stored.unwrap_or_default())
    }

    #[tracing::instrument(skip_all, fields(
        enabled = settings.enabled,
        hidden_sources = settings.hidden_sources.len(),
    ))]
    async fn save(
        &self,
        user_id: &RoxUserIdStr<'_>,
        settings: DailyBriefSettings,
    ) -> Result<DailyBriefSettings, DailyBriefError> {
        settings.validate()?;
        self.repo.save(user_id, &settings).await.map_err(internal)?;

        Ok(settings)
    }

    #[tracing::instrument(skip_all, fields(claimed = tracing::field::Empty))]
    async fn claim_day(
        &self,
        user_id: &RoxUserIdStr<'_>,
        day: NaiveDate,
    ) -> Result<bool, DailyBriefError> {
        // Every place on Earth is within a day of the server's UTC date. A date
        // further ahead comes from a wrong clock, and storing it would keep the
        // brief closed until that day.
        let today = Utc::now().date_naive();
        if (day - today).num_days().abs() > 1 {
            return Err(DailyBriefError::Invalid("the day is not today"));
        }

        let claimed = self.repo.claim_day(user_id, day).await.map_err(internal)?;
        tracing::Span::current().record("claimed", claimed);

        Ok(claimed)
    }
}
