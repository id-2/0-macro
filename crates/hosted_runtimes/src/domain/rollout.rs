//! Per-user rollout for computer surfaces: a product capability, on unless
//! the flag provider answers `false` for the caller.

use std::{future::Future, pin::Pin, sync::Arc};

use feature_flags::FeatureFlags;
use macro_user_id::user_id::MacroUserIdStr;

/// Shared web and backend rollout key, a product capability: it reads
/// `enable-macro-computers-v2` and is on unless the provider answers `false`.
pub const ENABLE_MACRO_COMPUTERS: feature_flags::ProductKey =
    feature_flags::product_key!("enable-macro-computers");

type Evaluate =
    dyn Fn(MacroUserIdStr<'static>) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync;

/// Computers are on when there is no provider, when the load fails and when
/// the key is missing. Only an explicit `false` for the caller disables them.
///
/// The rollout is not authorization. Team receipts, the attached fleet, sales
/// availability and the paid plan still guard every offer and purchase.
#[derive(Clone, Default)]
pub struct ComputerRollout {
    evaluate: Option<Arc<Evaluate>>,
}

impl ComputerRollout {
    /// Compose once with the service's bounded feature-flag provider.
    pub fn new<Flags: FeatureFlags + 'static>(flags: Flags) -> Self {
        let flags = Arc::new(flags);
        Self {
            evaluate: Some(Arc::new(move |user| {
                let flags = Arc::clone(&flags);
                Box::pin(async move {
                    feature_flags::product_enabled_for(Some(&*flags), &user, ENABLE_MACRO_COMPUTERS)
                        .await
                })
            })),
        }
    }

    /// Evaluate the authenticated Rox user, never a team or derived identity.
    /// A composition without a provider ([`Default`]) reads on.
    #[tracing::instrument(skip_all)]
    pub async fn enabled(&self, user_id: &MacroUserIdStr<'static>) -> bool {
        let Some(evaluate) = &self.evaluate else {
            return true;
        };
        evaluate(user_id.clone()).await
    }
}

#[cfg(test)]
mod test;
