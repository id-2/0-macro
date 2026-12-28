//! Ports (trait contracts) for the daily briefs domain.

use chrono::NaiveDate;
use rox_user_id::user_id::RoxUserIdStr;

use crate::models::{DailyBriefError, DailyBriefSettings, DailyBriefState};

/// Outbound persistence port for daily brief settings.
pub trait DailyBriefsRepo: Send + Sync + 'static {
    /// The error type returned by repository operations.
    type Err: std::error::Error + Send + Sync + 'static;

    /// The person's settings and last shown day, when they have any.
    fn state(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Option<DailyBriefState>, Self::Err>> + Send;

    /// Store the person's settings, replacing the ones they had and keeping
    /// the last shown day.
    fn save(
        &self,
        user_id: &RoxUserIdStr<'_>,
        settings: &DailyBriefSettings,
    ) -> impl Future<Output = Result<(), Self::Err>> + Send;

    /// Record that the brief opened on `day`, unless it already opened then or
    /// later or the person switched opening by itself off. True for the one
    /// caller that recorded it.
    fn claim_day(
        &self,
        user_id: &RoxUserIdStr<'_>,
        day: NaiveDate,
    ) -> impl Future<Output = Result<bool, Self::Err>> + Send;
}

/// Inbound service port: the daily briefs API used by drivers (HTTP).
pub trait DailyBriefsService: Send + Sync + 'static {
    /// The person's settings, or the defaults, and the last shown day.
    fn state(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<DailyBriefState, DailyBriefError>> + Send;

    /// Save the person's settings.
    fn save(
        &self,
        user_id: &RoxUserIdStr<'_>,
        settings: DailyBriefSettings,
    ) -> impl Future<Output = Result<DailyBriefSettings, DailyBriefError>> + Send;

    /// Whether the caller is the one that opens the person's brief on `day`,
    /// the date where the person is.
    fn claim_day(
        &self,
        user_id: &RoxUserIdStr<'_>,
        day: NaiveDate,
    ) -> impl Future<Output = Result<bool, DailyBriefError>> + Send;
}
