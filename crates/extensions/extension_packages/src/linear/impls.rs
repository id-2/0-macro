pub use super::host::{ConnectionState, Host, Stored};
use super::previous;
use super::service;
pub use super::service::{
    IssueSummary, LINEAR_MCP_URL, REMOTE_MCP_CONNECTION, REMOTE_MCP_READ_TOOLS,
    REMOTE_MCP_WRITE_TOOLS,
};

use serde_json::Value;

pub const PACKAGE_ID: &str = "rox.ext.linear";
pub const VERSION: &str = "0.1.1";
pub const VERSION_PREVIOUS: &str = previous::VERSION;

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticProblem {
    pub code: String,
    pub message_key: String,
}

#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

pub struct LinearPackage;

impl LinearPackage {
    pub const HANDLERS: &'static [&'static str] = &[
        "toolFindIssue",
        "toolTeamContext",
        "toolSearchIssues",
        "toolListIssues",
        "toolListProjects",
        "toolGetCycle",
        "toolRunView",
        "toolCommentIssue",
        "toolUpdateIssue",
        "toolBindThread",
        "toolRecordThreadWork",
        "onSessionClosed",
    ];

    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        service::dispatch_tool(host, &call).await
    }

    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<(), PackageError> {
        if event.name == "session.closed"
            && let Some(sid) = event.payload.get("sessionId").and_then(Value::as_str)
        {
            host.drop_session_handle(sid);
        }
        Ok(())
    }

    pub async fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        service::diagnose(host).await
    }

    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        service::delete_data(host).await
    }
}
