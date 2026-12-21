//! Whether a live-stream subscriber is an agent teammate, from `team_agents`.

use event_stream_core::ports::TeamAgentDirectory;
use futures::future::BoxFuture;
use rox_user_id::user_id::RoxUserIdStr;
use team_agents_core::ports::TeamAgentRepository;

/// Answers with the agent repository's lookup by primary key, once per stream.
pub struct TeamAgentStreamChecker<R> {
    repository: R,
}

impl<R> TeamAgentStreamChecker<R> {
    /// Wrap the agent repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
}

impl<R: TeamAgentRepository + Send + Sync + 'static> TeamAgentDirectory
    for TeamAgentStreamChecker<R>
{
    fn is_team_agent<'a>(
        &'a self,
        user: &'a RoxUserIdStr<'static>,
    ) -> BoxFuture<'a, Result<bool, rootcause::Report>> {
        Box::pin(async move {
            Ok(self
                .repository
                .get(user)
                .await
                .map_err(|error| rootcause::report!("team agent lookup failed: {error:?}"))?
                .is_some())
        })
    }
}
