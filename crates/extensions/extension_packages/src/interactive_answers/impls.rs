pub use super::markdown_policy::check_markdown;
pub use super::tool::{
    CardSettings, MAX_DEPTH, MAX_INPUT_BYTES, MAX_TEXT_BYTES, MAX_WIDGETS, ToolError,
    ToolErrorCode, ToolOutput, present,
};

/// Package id of the manifest.
pub const PACKAGE_ID: &str = "rox.interactive-answers";
/// Contribution id of the agent tool.
pub const TOOL_PRESENT: &str = "present";
/// Handler name of the agent tool in the manifest.
pub const HANDLER_PRESENT: &str = "toolPresent";
