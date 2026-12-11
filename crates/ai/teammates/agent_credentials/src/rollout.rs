//! The agent teammates rollout for an agent account.
//!
//! PostHog targets people (for example by email domain), and an agent's own
//! `@agents.macro.invalid` account never matches. So an agent's rollout is
//! its team's rollout as seen by the person who invited it: every surface an
//! agent itself calls (its enrollment, git, model and speech gateways, MCP
//! keys) evaluates [`AGENT_TEAMMATES_FLAG`] for the agent's creator
//! (`team_agents.created_by`), through [`agent_teammates_enabled`]. When the
//! creator's account was deleted (`created_by` is cleared), the team's owner
//! decides instead.
//!
//! Agent teammates are a product capability: on unless the provider answers
//! `false` for the creator. No flag provider, a failed load and a missing key
//! all read on. The identity lookup still fails closed: no `team_agents` row,
//! no one to follow, or a failed creator lookup all mean off, because then
//! the account is not a known agent teammate. A creator who later leaves the
//! team still decides: the flag is a rollout gate, not authorization, and a
//! team stops an agent by removing it.

use std::collections::HashMap;
use std::future::Future;

use feature_flags_core::FeatureFlags;
use rox_user_id::user_id::RoxUserIdStr;
use rootcause::Report;

use crate::AGENT_TEAMMATES_FLAG;

#[cfg(feature = "postgres")]
mod postgres;
#[cfg(test)]
mod test;

#[cfg(feature = "postgres")]
pub use postgres::{AgentSeat, PgAgentCreators};

/// Who invited each agent teammate.
pub trait AgentCreators: Send + Sync {
    /// The person whose rollout `agent` follows: who invited it, or its
    /// team's owner when that account is gone. `None` when the account is no
    /// agent teammate, or there is no one to follow.
    fn creator_of(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Option<RoxUserIdStr<'static>>, Report>> + Send;
}

/// Whether agent teammates are on for `agent`: the flag as its creator sees
/// it, on when the provider gives no answer. An agent without a creator or
/// team owner is off. See the [module docs](self).
///
/// Its span records the agent (as a telemetry id) and the outcome:
/// `agent_teammates.enabled`, or `agent_teammates.off_reason` when it is off
/// (`no_creator`, `creator_lookup_failed`, `flag_disabled`).
#[tracing::instrument(
    name = "agent_teammates.rollout",
    skip_all,
    fields(
        agent = %crate::telemetry_id(agent.as_ref()),
        agent_teammates.enabled = tracing::field::Empty,
        agent_teammates.off_reason = tracing::field::Empty,
    )
)]
pub async fn agent_teammates_enabled<Creators: AgentCreators, Flags: FeatureFlags>(
    creators: &Creators,
    flags: Option<&Flags>,
    agent: &RoxUserIdStr<'_>,
) -> bool {
    let span = tracing::Span::current();
    let off = |reason: &str| {
        span.record("agent_teammates.enabled", false);
        span.record("agent_teammates.off_reason", reason);
        false
    };

    let agent_id = crate::telemetry_id(agent.as_ref());

    let creator = match creators.creator_of(agent).await {
        Ok(Some(creator)) => creator,
        Ok(None) => {
            tracing::warn!(
                agent = %agent_id,
                "this agent has no creator or team owner; agent teammates are off for it"
            );
            return off("no_creator");
        }
        Err(error) => {
            tracing::warn!(
                agent = %agent_id,
                ?error,
                "could not read this agent's creator; agent teammates are off for it"
            );
            return off("creator_lookup_failed");
        }
    };

    // The creator's explicit answer, else on: no provider, a failed load and
    // a missing key do not stop a known agent teammate.
    let enabled =
        feature_flags_core::product_enabled_for(flags, &creator, AGENT_TEAMMATES_FLAG).await;
    span.record("agent_teammates.enabled", enabled);
    if !enabled {
        span.record("agent_teammates.off_reason", "flag_disabled");
    }
    enabled
}

/// An in-memory [`AgentCreators`] for tests. Agents without a creator set
/// have none.
#[derive(Clone, Default)]
pub struct FakeAgentCreators {
    creators: HashMap<RoxUserIdStr<'static>, RoxUserIdStr<'static>>,
}

impl FakeAgentCreators {
    /// Record that `creator` invited `agent`.
    pub fn set(&mut self, agent: RoxUserIdStr<'static>, creator: RoxUserIdStr<'static>) {
        self.creators.insert(agent, creator);
    }
}

impl AgentCreators for FakeAgentCreators {
    async fn creator_of(
        &self,
        agent: &RoxUserIdStr<'_>,
    ) -> Result<Option<RoxUserIdStr<'static>>, Report> {
        Ok(self.creators.get(agent).cloned())
    }
}
