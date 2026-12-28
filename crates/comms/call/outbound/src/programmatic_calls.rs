use feature_flags_core::{FeatureFlags, Flag};
use rox_user_id::user_id::RoxUserIdStr;

use call_core::ports::ProgrammaticCallGate;

/// A switch, off without a server answer (`is_enabled`). It is not a product
/// capability: it opens a new access path for API keys and agents into live
/// calls (explicit start, join and leave), and the flag is the only gate that
/// tells a program from a person there. It stays off until the provider
/// answers `true` for the caller.
const ENABLE_PROGRAMMATIC_CALLS: Flag = feature_flags_core::flags::ENABLE_PROGRAMMATIC_CALLS;

/// Evaluates the server-side call switch for each authenticated account.
pub struct FlaggedProgrammaticCalls<F>(pub F);

#[async_trait::async_trait]
impl<F: FeatureFlags + Send + Sync + 'static> ProgrammaticCallGate for FlaggedProgrammaticCalls<F> {
    async fn enabled_for(&self, caller: RoxUserIdStr<'_>) -> bool {
        match self.0.load(&caller).await {
            Ok(flags) => flags.is_enabled(ENABLE_PROGRAMMATIC_CALLS),
            Err(error) => {
                tracing::warn!(error = ?error, "failed to load programmatic call flag");
                false
            }
        }
    }
}
