//! AI a conversation pinned to its selected model may not start.
//!
//! The runtime keeps a pinned session's own turns on that model. What the
//! session's tools and code ask for elsewhere (an image, a classifier, a
//! rewrite, another agent) runs on models the pin rules out, so it is refused
//! here, where every such request is admitted.

use crate::{AdmissionFuture, AiAdmissionError, AiAdmissionService};
use agent_attribution::context;
use ai_usage_core::AiFeature;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use std::sync::Arc;

#[cfg(test)]
mod test;

tokio::task_local! {
    static CALLER: Uuid;
}

/// Run a tool call that agent session `session` makes in this process: AI it
/// asks for is held to the session's pin. A task `call` spawns doesn't inherit
/// this.
pub async fn called_by_session<T>(session: Uuid, call: impl Future<Output = T>) -> T {
    CALLER.scope(session, call).await
}

/// Tells which agent sessions are pinned. Object-safe, so hosts share one
/// erased.
#[async_trait::async_trait]
pub trait PinnedSessions: Send + Sync + 'static {
    /// Whether `session` is pinned to its selected model. A session that no
    /// longer exists is an error, not an unpinned one.
    async fn is_pinned(&self, session: Uuid) -> Result<bool, rootcause::Report>;
}

/// Refuses AI that a pinned session's tools or code ask for, and asks `inner`
/// about everything else.
pub struct PinnedSessionAdmission {
    inner: Arc<dyn AiAdmissionService>,
    sessions: Arc<dyn PinnedSessions>,
}

impl PinnedSessionAdmission {
    /// Put `sessions` in front of `inner`.
    pub fn new(inner: Arc<dyn AiAdmissionService>, sessions: Arc<dyn PinnedSessions>) -> Self {
        Self { inner, sessions }
    }
}

impl AiAdmissionService for PinnedSessionAdmission {
    fn admit<'a>(&'a self, user: &'a RoxUserIdStr<'_>, feature: AiFeature) -> AdmissionFuture<'a> {
        // Read here, not in the future, which may be polled in another task.
        let session = CALLER
            .try_with(|session| *session)
            .ok()
            .or_else(context::current_session)
            .filter(|_| runs_a_model(feature));
        Box::pin(async move {
            if let Some(session) = session {
                match self.sessions.is_pinned(session).await {
                    Ok(false) => {}
                    Ok(true) => {
                        tracing::info!(%session, ?feature, "refused other AI to a pinned session");
                        return Err(AiAdmissionError::ProcessingPinned);
                    }
                    Err(error) => {
                        tracing::error!(?error, %session, "could not tell whether a session is pinned");
                        return Err(AiAdmissionError::Unavailable);
                    }
                }
            }
            self.inner.admit(user, feature).await
        })
    }
}

/// Whether `feature` hands what it is given to a model. A web search is a
/// query to a search engine that the session's own model reads the answer of.
fn runs_a_model(feature: AiFeature) -> bool {
    feature != AiFeature::WebSearch
}
