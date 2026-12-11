//! Server module of `rox.connections.manager` (D15: Connections / Подключения).
//!
//! Manages connected apps and custom remote MCP servers on top of Rox's core
//! `mcp_servers` store: form validation (ported from DeepSeek Harness
//! `dsh-client-ui-connectors`, MIT), host allowlist & SSRF guard, connection
//! probing, tool invocation with immediate disable teardown, diagnostics, and
//! clean extension data deletion.

pub mod form;
pub mod host;
pub mod previous;
pub mod service;

#[cfg(test)]
mod test;

pub use form::{AddressPolicy, AuthKind, DraftHeader, DraftProblem, ServerDraft, TransportKind};
pub use host::{ConnectedAppRow, Host, McpServerRow, ProbedTool, Stored};
pub use service::{ProbeRecord, ServerWithProbe, UnifiedConnections};

use serde_json::Value;

/// Permanent package id.
pub const PACKAGE_ID: &str = "rox.connections.manager";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous bundled release version (rollback target).
pub const VERSION_PREVIOUS: &str = previous::VERSION;

/// Error returned by package handlers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn invalid(detail: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            detail: detail.into(),
        }
    }

    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// One diagnostic finding for the Diagnostics view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticProblem {
    pub code: String,
    pub message_key: String,
}

/// One agent tool call delivered by the platform.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub session_id: Option<String>,
    pub input: Value,
}

/// One server event envelope.
#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

/// Static entry point registered in `SERVER_ENTRIES` for `rox.connections.manager`.
pub struct ConnectionsManager;

impl ConnectionsManager {
    /// Server handlers matching `rox-extension.json`.
    pub const HANDLERS: &'static [&'static str] =
        &["toolProbeServer", "toolInvokeTool", "onSessionClosed"];

    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        service::dispatch_tool(host, &call).await
    }

    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<(), PackageError> {
        if event.name == "session.closed"
            && let Some(sid) = event.payload.get("sessionId").and_then(Value::as_str)
        {
            let _ = host.storage_delete(&format!("session-cache/{sid}")).await;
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
