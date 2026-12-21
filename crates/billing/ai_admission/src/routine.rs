//! Paid AI a routine's run asks for needs its owner's consent, whichever
//! endpoint the run's code reaches it through.

use crate::{AdmissionFuture, AiAdmissionError, AiAdmissionService};
use agent_attribution::context::{self, RoutineRun};
use ai_usage_core::{AiFeature, is_billable_feature};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;

#[cfg(test)]
mod test;

/// Whether a routine may spend its owner's AI allowance now.
pub trait RoutineConsents: Send + Sync + 'static {
    /// Succeeds only under a consent of `run`'s routine that is confirmed at
    /// this moment. A refusal has the owner asked for one.
    /// [`AiAdmissionError::RoutineConsent`] refuses the work;
    /// [`AiAdmissionError::Unavailable`] when it can't be read.
    fn check(&self, run: RoutineRun) -> AdmissionFuture<'_>;
}

/// Asks for the routine's consent before `inner` when the request being
/// served is a routine run's, as its credential signs it. A person's request,
/// a dry run, and a feature nobody pays for go straight to `inner`.
pub struct RoutineConsentAdmission {
    inner: Arc<dyn AiAdmissionService>,
    consents: Arc<dyn RoutineConsents>,
}

impl RoutineConsentAdmission {
    /// Put `consents` in front of `inner`.
    pub fn new(inner: Arc<dyn AiAdmissionService>, consents: Arc<dyn RoutineConsents>) -> Self {
        Self { inner, consents }
    }
}

impl AiAdmissionService for RoutineConsentAdmission {
    fn admit<'a>(&'a self, user: &'a RoxUserIdStr<'_>, feature: AiFeature) -> AdmissionFuture<'a> {
        // Read here, not in the future, which may be polled in another task.
        let run = context::current_routine_run().filter(|_| is_billable_feature(feature));
        Box::pin(async move {
            if let Some(run) = run {
                self.consents.check(run).await?;
            }
            self.inner.admit(user, feature).await
        })
    }
}

/// For a host that serves no requests from routine code: it refuses any that
/// arrive.
pub struct NoRoutineRequests;

impl RoutineConsents for NoRoutineRequests {
    fn check(&self, _: RoutineRun) -> AdmissionFuture<'_> {
        Box::pin(async { Err(AiAdmissionError::RoutineConsent) })
    }
}
