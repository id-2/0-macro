//! Previous release `0.1.0` of `rox.session-handoff` (rollback target).

use super::{HandoffHost, PackageError, SessionHandoff};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct SessionHandoffV010;

impl SessionHandoffV010 {
    pub const HANDLERS: &'static [&'static str] = SessionHandoff::HANDLERS;

    pub fn call_tool<H: HandoffHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        SessionHandoff::call_tool(host, contribution_id, input)
    }
}
