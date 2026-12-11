//! Provider readiness for every caller and the per-user agent vault rollout.
//! Human admission reads no flag: identity, membership, grants and policy decide
//! access, so a failed flag load cannot lock a person out.
use crate::domain::{agent::ports::AgentAvailability, models::Error, ports::Availability};
use async_trait::async_trait;
use feature_flags::{FeatureFlags, FlagSnapshot, FlagValue};

/// Agent vault rollout key, read from each user's own snapshot.
pub const AGENT_VAULT_FLAG: &str = "enable-agent-vault";

/// Provider readiness and the agent vault rollout.
pub struct PasswordAvailability<F> {
    /// Evaluator for `AGENT_VAULT_FLAG` only; human admission never loads it.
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
    async fn agent_vault_enabled(&self, user: &macro_user_id::user_id::MacroUserIdStr<'_>) -> bool {
        // Each user's own snapshot: an agent never inherits its responsible
        // human's rollout. Off, missing or failed evaluation is disabled.
        self.flags
            .load(user)
            .await
            .is_ok_and(|flags| flags.is_enabled(AGENT_VAULT_FLAG))
    }
    fn provider_configured(&self) -> bool {
        self.provider_configured
    }
}

/// Explicit local-only development snapshot, selected at the composition root.
/// It turns the agent vault key on. The composed `NoAgents` directory still
/// refuses every agent, so the key alone creates no agent catalogue.
pub struct LocalPasswordsFlags;
impl FeatureFlags for LocalPasswordsFlags {
    async fn load(
        &self,
        _: &macro_user_id::user_id::MacroUserIdStr<'_>,
    ) -> Result<FlagSnapshot, rootcause::Report> {
        Ok(FlagSnapshot::new([(
            AGENT_VAULT_FLAG.into(),
            FlagValue::Boolean(true),
        )]))
    }
}
#[cfg(test)]
mod test;
