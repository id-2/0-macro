//! Provider readiness for every caller and the per-user agent vault rollout.
//! Human admission reads no flag: identity, membership, grants and policy decide
//! access, so a failed flag load cannot lock a person out.
use async_trait::async_trait;
use passwords_core::{agent::ports::AgentAvailability, models::Error, ports::Availability};
use {
    feature_flags_core::FeatureFlags, feature_flags_core::FlagSnapshot,
    feature_flags_core::FlagValue,
};

/// The agent teammates product capability key (`enable-agent-teammates-v2`):
/// agent routes evaluate it on the responsible human's snapshot. There is no
/// separate agent vault flag.
pub use agent_credentials::AGENT_TEAMMATES_FLAG;

/// Provider readiness and the agent vault rollout.
pub struct PasswordAvailability<F> {
    /// Evaluator for [`AGENT_TEAMMATES_FLAG`] only; human admission never loads it.
    pub flags: F,
    /// True only when the complete explicit provider configuration is present.
    pub provider_configured: bool,
}
impl<F: FeatureFlags> Availability for PasswordAvailability<F> {
    fn require_provider(&self) -> Result<(), Error> {
        if !self.provider_configured {
            return Err(Error::Unavailable);
        }
        Ok(())
    }
}

#[async_trait]
impl<F: FeatureFlags> AgentAvailability for PasswordAvailability<F> {
    #[tracing::instrument(skip_all, name = "passwords.agent.admission.flags")]
    async fn agent_vault_enabled(&self, user: &rox_user_id::user_id::RoxUserIdStr<'_>) -> bool {
        // Only `user`'s snapshot: on agent routes the agent's responsible
        // human. A product capability: on unless `user`'s snapshot explicitly
        // disables `AGENT_TEAMMATES_FLAG`.
        feature_flags_core::product_enabled_for(Some(&self.flags), user, AGENT_TEAMMATES_FLAG).await
    }
    fn provider_configured(&self) -> bool {
        self.provider_configured
    }
}

/// Explicit local-only development snapshot, selected at the composition root.
/// It turns the agent teammates key on. The composed `NoAgents` directory still
/// refuses every agent, so the key alone creates no agent catalogue.
pub struct LocalPasswordsFlags;
impl FeatureFlags for LocalPasswordsFlags {
    async fn load(
        &self,
        _: &rox_user_id::user_id::RoxUserIdStr<'_>,
    ) -> Result<FlagSnapshot, rootcause::Report> {
        Ok(FlagSnapshot::new([(
            AGENT_TEAMMATES_FLAG.into(),
            FlagValue::Boolean(true),
        )]))
    }
}
#[cfg(test)]
mod test;

#[cfg(test)]
mod lifecycle_test;
