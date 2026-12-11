//! Who may use event triggers: a product capability, on for every routine
//! owner unless the PostHog flag answers `false` for them.

use std::future::Future;

use feature_flags::FeatureFlags;
use macro_user_id::user_id::MacroUserIdStr;
use rootcause::Report;

#[cfg(test)]
mod test;

/// PostHog rollout shared with the web app's trigger menu. A product
/// capability: it reads `enable-event-routines-v2`.
pub const EVENT_ROUTINES_FLAG: feature_flags::ProductKey =
    feature_flags::product_key!("enable-event-routines");

/// Whether a user may save event triggers and have them run.
pub trait EventRoutineRollout: Send + Sync + 'static {
    /// An implementation that cannot decide returns an error; each caller
    /// decides what an undecided rollout means for it.
    fn enabled_for(
        &self,
        user: &MacroUserIdStr<'_>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;
}

/// Composition without a flag source: event triggers are on for everyone.
#[derive(Debug, Clone, Copy, Default)]
pub struct EventRoutinesOn;

impl EventRoutineRollout for EventRoutinesOn {
    async fn enabled_for(&self, _user: &MacroUserIdStr<'_>) -> Result<bool, Report> {
        Ok(true)
    }
}

/// Reads [`EVENT_ROUTINES_FLAG`] for each owner.
#[derive(Debug, Clone)]
pub struct FlaggedEventRoutines<F>(F);

impl<F> FlaggedEventRoutines<F> {
    pub fn new(flags: F) -> Self {
        Self(flags)
    }
}

impl<F: FeatureFlags + 'static> EventRoutineRollout for FlaggedEventRoutines<F> {
    /// The owner's explicit answer, else on: a failed load and a missing key
    /// keep event triggers available. Only an explicit `false` turns them off.
    #[tracing::instrument(name = "routine.event_routines_flag", err, skip_all)]
    async fn enabled_for(&self, user: &MacroUserIdStr<'_>) -> Result<bool, Report> {
        Ok(feature_flags::product_enabled_or_fallback(
            self.0.load(user).await,
            EVENT_ROUTINES_FLAG,
        ))
    }
}

/// A deployment without a flag source keeps event triggers on.
impl<R: EventRoutineRollout> EventRoutineRollout for Option<R> {
    async fn enabled_for(&self, user: &MacroUserIdStr<'_>) -> Result<bool, Report> {
        match self {
            Some(rollout) => rollout.enabled_for(user).await,
            None => Ok(true),
        }
    }
}
