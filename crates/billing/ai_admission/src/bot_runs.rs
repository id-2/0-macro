//! Admission of the AI work a personal bot's background run does.
//!
//! The daily limit admits such a run and sets aside what it may spend, so the
//! user's chat allowance has no say in it. The run's id is its agent session's
//! id: whoever works for a session says so with [`in_session`], and
//! [`BotRunAdmission`] then asks whether the limit admitted that session's run.
//! Everything else, a conversation with the same bot included, is admitted
//! against the allowance as before.

use std::sync::Arc;

use ai_usage_core::AiFeature;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;

use crate::bot_limit::BotLimitError;
use crate::{AdmissionFuture, AiAdmissionError, AiAdmissionService};

#[cfg(test)]
mod test;

tokio::task_local! {
    static SESSION: Uuid;
}

/// Do `work` for agent session `session`: AI it admits is that session's. A
/// task `work` spawns doesn't inherit this.
pub async fn in_session<T>(session: Uuid, work: impl Future<Output = T>) -> T {
    SESSION.scope(session, work).await
}

/// Tells the runs the daily limit admitted. Object-safe, so hosts share one
/// erased.
#[async_trait::async_trait]
pub trait AdmittedRuns: Send + Sync + 'static {
    /// Whether `run` is in progress and the daily limit set aside what it may
    /// spend.
    async fn is_admitted(&self, run: Uuid) -> Result<bool, BotLimitError>;
}

/// Admits a personal bot's background run by its daily limit, and everything
/// else with the admission it wraps.
pub struct BotRunAdmission {
    allowance: Arc<dyn AiAdmissionService>,
    runs: Arc<dyn AdmittedRuns>,
}

impl BotRunAdmission {
    /// Ask `runs` about work done for a session and `allowance` about the rest.
    pub fn new(allowance: Arc<dyn AiAdmissionService>, runs: Arc<dyn AdmittedRuns>) -> Self {
        Self { allowance, runs }
    }
}

impl AiAdmissionService for BotRunAdmission {
    fn admit<'a>(&'a self, user: &'a RoxUserIdStr<'_>, feature: AiFeature) -> AdmissionFuture<'a> {
        let Ok(session) = SESSION.try_with(|session| *session) else {
            return self.allowance.admit(user, feature);
        };
        Box::pin(async move {
            match self.runs.is_admitted(session).await {
                Ok(true) => Ok(()),
                Ok(false) => self.allowance.admit(user, feature).await,
                Err(error) => {
                    tracing::error!(?error, %session, "could not tell whether a bot's run is admitted");
                    Err(AiAdmissionError::Unavailable)
                }
            }
        })
    }
}
