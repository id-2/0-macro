//! Who may use event triggers: a product capability, on for every routine
//! owner unless the PostHog flag answers `false` for them.

use std::future::Future;

use feature_flags_core::FeatureFlags;
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;

#[cfg(test)]
mod test;

/// PostHog rollout shared with the web app's trigger menu. A product
/// capability: it reads `enable-event-routines-v2`.
pub const EVENT_ROUTINES_FLAG: feature_flags_core::ProductKey =
    feature_flags_core::product_key!("enable-event-routines");

/// PostHog rollout of the `email.labeled` trigger, on top of
/// [`EVENT_ROUTINES_FLAG`], shared with the web app's trigger menu.
pub const EMAIL_LABELED_FLAG: feature_flags_core::Flag =
    feature_flags_core::flags::ENABLE_EMAIL_LABELED_TRIGGER;

/// PostHog rollout of the `task.due` and `task.starting` triggers, on top
/// of [`EVENT_ROUTINES_FLAG`], shared with the web app's trigger menu.
pub const TASK_DATE_TRIGGERS_FLAG: feature_flags_core::Flag =
    feature_flags_core::flags::ENABLE_TASK_DATE_TRIGGERS;

/// PostHog rollout of sub-routine definitions (a routine's `sub_routines`
/// and a spawned routine's `inputs`). Replicas older than them refuse a task
/// holding either, so they are written only once every replica reads them.
pub const SUB_ROUTINES_FLAG: feature_flags_core::Flag =
    feature_flags_core::flags::ENABLE_ROUTINE_SUB_ROUTINES;

/// Whether a user may save event triggers and have them run.
pub trait EventRoutineRollout: Send + Sync + 'static {
    /// A failed flag load is an error; each caller decides its fallback.
    fn enabled_for(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether a user may save `email.labeled` triggers and have them run.
    fn email_labels_enabled_for(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether a user may save `task.due` and `task.starting` triggers and
    /// have them run.
    fn task_dates_enabled_for(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Whether a user may save routines that define sub-routines, and spawn
    /// them ([`SUB_ROUTINES_FLAG`]).
    fn sub_routines_enabled_for(
        &self,
        user: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<bool, Report>> + Send;
}

/// Composition without a flag source: event triggers are on for everyone.
#[derive(Debug, Clone, Copy, Default)]
pub struct EventRoutinesOn;

impl EventRoutineRollout for EventRoutinesOn {
    async fn enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(true)
    }

    async fn email_labels_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }

    async fn task_dates_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }

    async fn sub_routines_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }
}

/// Composition with event triggers explicitly disabled for everyone.
#[derive(Debug, Clone, Copy, Default)]
pub struct EventRoutinesOff;

impl EventRoutineRollout for EventRoutinesOff {
    async fn enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }

    async fn email_labels_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }

    async fn task_dates_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }

    async fn sub_routines_enabled_for(&self, _user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(false)
    }
}

/// Reads [`EVENT_ROUTINES_FLAG`], [`EMAIL_LABELED_FLAG`] and
/// [`TASK_DATE_TRIGGERS_FLAG`] for each owner. In hosted dev a flag with a
/// `dev` value in `feature-flags.json` reads it; the rest ask PostHog.
#[derive(Debug, Clone)]
pub struct FlaggedEventRoutines<F> {
    flags: F,
}

impl<F> FlaggedEventRoutines<F> {
    pub fn new(flags: F) -> Self {
        Self { flags }
    }
}

impl<F: FeatureFlags + 'static> EventRoutineRollout for FlaggedEventRoutines<F> {
    /// The owner's explicit answer, else on: a failed load and a missing key
    /// keep event triggers available. Only an explicit `false` turns them off.
    #[tracing::instrument(name = "routine.event_routines_flag", err, skip_all)]
    async fn enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(feature_flags_core::product_enabled_or_fallback(
            self.flags.load(user).await,
            EVENT_ROUTINES_FLAG,
        ))
    }

    #[tracing::instrument(name = "routine.email_labeled_flag", err, skip_all)]
    async fn email_labels_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(self.flags.load(user).await?.is_enabled(EMAIL_LABELED_FLAG))
    }

    #[tracing::instrument(name = "routine.task_date_triggers_flag", err, skip_all)]
    async fn task_dates_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(self
            .flags
            .load(user)
            .await?
            .is_enabled(TASK_DATE_TRIGGERS_FLAG))
    }

    #[tracing::instrument(name = "routine.sub_routines_flag", err, skip_all)]
    async fn sub_routines_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        Ok(self.flags.load(user).await?.is_enabled(SUB_ROUTINES_FLAG))
    }
}

/// A deployment without a flag source keeps event triggers on.
impl<R: EventRoutineRollout> EventRoutineRollout for Option<R> {
    async fn enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        match self {
            Some(rollout) => rollout.enabled_for(user).await,
            None => Ok(true),
        }
    }

    async fn email_labels_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        match self {
            Some(rollout) => rollout.email_labels_enabled_for(user).await,
            None => Ok(false),
        }
    }

    async fn task_dates_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        match self {
            Some(rollout) => rollout.task_dates_enabled_for(user).await,
            None => Ok(false),
        }
    }

    async fn sub_routines_enabled_for(&self, user: &RoxUserIdStr<'_>) -> Result<bool, Report> {
        match self {
            Some(rollout) => rollout.sub_routines_enabled_for(user).await,
            None => Ok(false),
        }
    }
}
