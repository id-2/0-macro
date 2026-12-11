//! Server module of the built-in package `rox.work-progress` (dossier D01).
//!
//! The agent publishes a task tree for its session and updates task status. The
//! module stores one storage value per task (`tree/<sessionId>/<taskId>`) and one
//! index per session (`meta/<sessionId>`), mirrors the ACP plan of the session
//! into the tree on `session.plan-updated`, and writes timed reports through one
//! `model.complete` call per due report.
//!
//! Every effect goes through [`Host`]. The module never reads a table, a raw
//! session log or a secret, and holds no state between calls. All data is
//! package data of `(profile_id, package_id)`; the platform keys it.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-timeline` (MIT, Copyright (c)
//! 2026 Magolor; Copyright (c) 2026 DeepSeek) and kermanx/dsh-progress-check (MIT,
//! Copyright (c) 2026 kermanx). Notices: `extensions/rox.work-progress/NOTICE.md`.

mod events;
mod host;
mod periods;
mod report;
mod tools;
mod tree;

#[cfg(test)]
mod test;

pub use host::{Host, ModelRequest, SessionPlan, SessionPlanEntry, SessionSnapshot, Stored};
pub use periods::{due_level, valid_intervals};
pub use tree::{Measure, Task, TaskStatus, measure};

use serde_json::Value;

/// Package id, as in the manifest.
pub const PACKAGE_ID: &str = "rox.work-progress";
/// Release this module implements.
pub const VERSION: &str = "0.1.0";

/// Upper bound on tasks per session tree (setting `max-tasks` may lower it).
pub const MAX_TASKS: usize = 1000;
/// Update ids remembered per task and per session index, for idempotent replay.
pub const APPLIED_IDS_KEPT: usize = 64;
/// Response bytes requested from `model.complete` for one report.
pub const REPORT_RESPONSE_BYTES: u32 = 65_536;

/// A refusal with one code of contract section 6.6.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    /// Contract error code, for example `invalid_input`.
    pub code: &'static str,
    /// English detail for the model or the log. Never contains stored data.
    pub detail: String,
}

impl PackageError {
    /// `invalid_input` with a detail.
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            detail: detail.into(),
        }
    }

    /// Any code with a detail.
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// One agent tool call as the platform hands it over after `decide_tool_call`.
#[derive(Clone, Debug)]
pub struct ToolCall {
    /// Contribution id of the tool, for example `progress-update`.
    pub contribution_id: String,
    /// Stable across provider retries; the handler is safe to repeat for it.
    pub call_id: String,
    /// Session the call runs in, from `Caller.session_id`. Never from arguments.
    pub session_id: Option<String>,
    /// Arguments, already validated against `inputSchema` by the platform.
    pub input: Value,
}

/// One event delivery (contract section 11 envelope).
#[derive(Clone, Debug)]
pub struct EventDelivery {
    /// Stable across redelivery.
    pub event_id: String,
    /// Event name, for example `session.plan-updated`.
    pub name: String,
    /// Payload: ids only.
    pub payload: Value,
}

/// One background run.
#[derive(Clone, Debug)]
pub struct TaskRun {
    /// Contribution id, `report-timer`.
    pub contribution_id: String,
    /// Run id from `extension_task_schedules.last_run_id`.
    pub run_id: String,
}

/// Entry points the `extension_packages` static table calls. The handler names
/// match `contributions[].handler` of `rox-extension.json`.
pub struct WorkProgress;

impl WorkProgress {
    /// Server handler names, for the validator's `ModuleExports`.
    pub const HANDLERS: &'static [&'static str] = &[
        "toolProgressPlan",
        "toolProgressUpdate",
        "toolProgressRead",
        "onSessionChange",
        "runReports",
    ];

    /// Runs one agent tool.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "progress-plan" => tools::plan(host, &call).await,
            "progress-update" => tools::update(host, &call).await,
            "progress-read" => tools::read(host, &call).await,
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    /// Handles one server event.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<(), PackageError> {
        events::on_event(host, &event).await
    }

    /// Runs one background task run.
    pub async fn run_task<H: Host>(host: &H, run: TaskRun) -> Result<(), PackageError> {
        match run.contribution_id.as_str() {
            "report-timer" => report::run_reports(host, &run).await,
            other => Err(PackageError::new(
                "not_found",
                format!("unknown task {other}"),
            )),
        }
    }
}
