//! Previous release (0.1.0) of `rox.agent-browser` for rollback compatibility.

use super::{AgentBrowser, BrowserHost, PackageError};
use serde_json::Value;

pub const PACKAGE_ID: &str = "rox.agent-browser";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = super::HANDLERS;

/// Entry point for rollback release `0.1.0` (compatible storage schema with `0.1.1`).
pub fn dispatch_tool<H: BrowserHost>(
    host: &mut H,
    tool_id: &str,
    caller_session_id: &str,
    input: &Value,
) -> Result<Value, PackageError> {
    AgentBrowser::dispatch_tool(host, tool_id, caller_session_id, input)
}
