//! Whether a session's conversation is pinned to its selected model.
//!
//! A runtime that can pin offers it as the [`PROCESSING_CONFIG_ID`] session
//! setting and enforces it on its own turns. The log writer copies the setting
//! onto the session row before any viewer sees it confirmed, and work outside
//! the runtime (titles, activity lines, AI a session's tools or code start)
//! reads it there: a pinned conversation goes to no other model.

use agent_fold_core::session_config::{SessionConfigKind, SessionConfigOption};

#[cfg(test)]
mod test;

/// ACP id of the processing selector.
pub const PROCESSING_CONFIG_ID: &str = "processing";

/// The selector's value that pins the conversation to the selected model.
pub const PROCESSING_PINNED: &str = "pinned";

/// The model that names a conversation that is not pinned.
pub const TITLE_MODEL: &str = "anthropic/claude-haiku-4-5";

/// The model that words the live status line of one that is not pinned.
pub const ACTIVITY_MODEL: &str = "rox/rox-r1-max";

/// Whether `options` pin the conversation, or `None` when the runtime has no
/// processing setting.
#[must_use]
pub fn pinned(options: &[SessionConfigOption]) -> Option<bool> {
    options
        .iter()
        .find(|option| option.id == PROCESSING_CONFIG_ID)
        .and_then(|option| match &option.kind {
            SessionConfigKind::Select { current_value, .. } => {
                Some(current_value == PROCESSING_PINNED)
            }
            SessionConfigKind::Boolean { .. } => None,
        })
}
