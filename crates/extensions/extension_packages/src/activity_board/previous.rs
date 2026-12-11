//! Previous release `0.1.0` of `rox.activity-board` (rollback target).

use super::{ActivityBoard, ActivityBoardHost, PackageError, SessionActivity};
use serde_json::Value;

pub const VERSION: &str = "0.1.0";

pub struct ActivityBoardV010;

impl ActivityBoardV010 {
    pub const HANDLERS: &'static [&'static str] = ActivityBoard::HANDLERS;

    pub fn on_event<H: ActivityBoardHost>(
        host: &H,
        event_id: &str,
        activity: SessionActivity,
    ) -> Result<bool, PackageError> {
        ActivityBoard::on_event(host, event_id, activity)
    }

    pub fn call_tool<H: ActivityBoardHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        ActivityBoard::call_tool(host, contribution_id, input)
    }
}
