//! Server module of `rox.activity-board` (B14, adapted from bb `agent-board` MIT).
//!
//! Cross-project agent work board with runtime health, Needs Attention queue,
//! completion tracking, explicit staleness indication on source drop, and
//! duplicate-free reconciliation on reconnect.

pub mod engine;
pub mod model;
pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use engine::BoardEngine;
pub use model::{
    BoardCard, BoardColumn, BoardSnapshot, ExecutorHealth, Freshness, GroupBy, ProjectGroup,
    SessionActivity,
};

pub const PACKAGE_ID: &str = "rox.activity-board";
pub const VERSION: &str = "0.1.1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub trait ActivityBoardHost {
    fn now_ms(&self) -> i64;
    fn stale_after_seconds(&self) -> u64;
    fn group_by(&self) -> GroupBy;
    fn recent_completed_limit(&self) -> usize;
    fn engine(&self) -> &BoardEngine;
}

pub struct ActivityBoard;

impl ActivityBoard {
    pub const HANDLERS: &'static [&'static str] = &["onSessionEvent", "toolActivityBoardShow"];

    pub fn on_event<H: ActivityBoardHost>(
        host: &H,
        event_id: &str,
        activity: SessionActivity,
    ) -> Result<bool, PackageError> {
        Ok(host
            .engine()
            .upsert_event(event_id, activity, host.now_ms()))
    }

    pub fn call_tool<H: ActivityBoardHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "activity-board-show" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let project_filter = input.get("projectId").and_then(Value::as_str);
        let include_completed = input
            .get("includeCompleted")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let limit = if include_completed {
            host.recent_completed_limit()
        } else {
            0
        };
        let snapshot = host.engine().build_snapshot(
            host.group_by(),
            limit,
            host.now_ms(),
            host.stale_after_seconds(),
            project_filter,
        );
        Ok(json!(snapshot))
    }

    pub fn delete_data<H: ActivityBoardHost>(host: &H) -> usize {
        host.engine().clear_all()
    }
}
