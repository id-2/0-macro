use crm_core::email_privacy::ThreadExclusionGate;
use feature_flags_core::FeatureFlags;
use rox_user_id::user_id::RoxUserIdStr;

<<<<<<< HEAD
/// Shared with the web registry. A product capability: it reads
/// `enable-crm-thread-exclusions-v2` and is on unless the provider answers
/// `false` for the caller.
pub const ENABLE_CRM_THREAD_EXCLUSIONS: feature_flags_core::ProductKey =
    feature_flags_core::product_key!("enable-crm-thread-exclusions");
||||||| 969dd62ca1
/// Shared with the web registry; missing flags remain off in every environment.
pub const ENABLE_CRM_THREAD_EXCLUSIONS: &str = "enable-crm-thread-exclusions";
=======
/// Shared with the web registry; missing flags remain off in every environment.
pub const ENABLE_CRM_THREAD_EXCLUSIONS: feature_flags_core::Flag =
    feature_flags_core::flags::ENABLE_CRM_THREAD_EXCLUSIONS;
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

/// Loads the authenticated caller's rollout snapshot without granting ownership.
pub struct FlaggedThreadExclusions<F>(pub F);

impl<F> std::fmt::Debug for FlaggedThreadExclusions<F> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FlaggedThreadExclusions")
            .finish_non_exhaustive()
    }
}

#[async_trait::async_trait]
impl<F: FeatureFlags + Send + Sync> ThreadExclusionGate for FlaggedThreadExclusions<F> {
    /// The caller's explicit answer, else on: a failed load and a missing key
    /// keep thread exclusions available. The team receipt and the caller's
    /// own contribution rows still decide what the write can touch.
    #[tracing::instrument(name = "crm.thread_exclusions.availability", skip_all)]
    async fn enabled_for(&self, caller: RoxUserIdStr<'_>) -> bool {
        feature_flags_core::product_enabled_for(
            Some(&self.0),
            &caller,
            ENABLE_CRM_THREAD_EXCLUSIONS,
        )
        .await
    }
}

#[cfg(test)]
mod test;
