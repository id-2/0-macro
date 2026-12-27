//! Provider readiness for every caller and the per-user agent vault rollout.
//! Human admission reads no flag: identity, membership, grants and policy decide
//! access, so a failed flag load cannot lock a person out.
use async_trait::async_trait;
use passwords_core::{agent::ports::AgentAvailability, models::Error, ports::Availability};
use {feature_flags_core::FeatureFlags, feature_flags_core::FlagSnapshot};

<<<<<<< HEAD
/// The agent teammates product capability key (`enable-agent-teammates-v2`):
/// agent routes evaluate it on the responsible human's snapshot. There is no
/// separate agent vault flag.
||||||| 969dd62ca1
/// Per-user rollout key shared with the web registry.
pub const PASSWORDS_FLAG: &str = "enable-passwords-v1";
/// The agent teammates product flag: agent routes require it with
/// `PASSWORDS_FLAG`. There is no separate agent vault flag.
=======
/// Per-user rollout key shared with the web registry.
pub const PASSWORDS_FLAG: feature_flags_core::Flag = feature_flags_core::flags::ENABLE_PASSWORDS_V1;
/// The agent teammates product flag: agent routes require it with
/// `PASSWORDS_FLAG`. There is no separate agent vault flag.
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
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

<<<<<<< HEAD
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
||||||| 969dd62ca1
/// Explicit local-only development snapshot, selected at the composition root.
pub struct LocalPasswordsFlags;
impl FeatureFlags for LocalPasswordsFlags {
    async fn load(
        &self,
        _: &rox_user_id::user_id::RoxUserIdStr<'_>,
    ) -> Result<FlagSnapshot, rootcause::Report> {
        Ok(FlagSnapshot::new([
            (PASSWORDS_FLAG.into(), FlagValue::Boolean(true)),
            (AGENT_TEAMMATES_FLAG.into(), FlagValue::Boolean(true)),
        ]))
    }
}
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
#[cfg(test)]
mod test;

#[cfg(test)]
mod lifecycle_test;
