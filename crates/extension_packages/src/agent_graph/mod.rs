//! Server module for `rox.agent-graph` (dossier B09, version 0.1.1).
//!
//! Handles server-side graph lifecycle events (`session.opened`,
//! `session.turn-started`, `session.turn-finished`, `session.closed`,
//! `task.linked`), maintaining an idempotent, visibility-checked lineage index
//! in package storage without exposing hidden sessions or branches.
//!
//! Adapted from nathancolgate/bb-plugin-agent-graph (MIT, Copyright (c) 2026
//! Nathan Colgate) at commit da50e63e063a147aa57041aa9e4664cc4e2f6406.
//! Notices: `extensions/rox.agent-graph/NOTICE`.

pub mod host;
pub mod reducer;

#[cfg(test)]
mod test;

pub use host::{Host, SessionSnapshot, Stored, TaskSnapshot};
pub use reducer::{GraphEdge, GraphNode, GraphSnapshot, NodeKind, NodeStatus};

use serde_json::Value;

/// Package id, matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agent-graph";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version supported for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";
/// Maximum number of nodes retained in a single graph projection.
pub const MAX_NODES: usize = 1500;
/// Storage key for the server-maintained visible lineage index.
pub const LINEAGE_KEY: &str = "lineage/index";

/// Typed refusal with a contract section 6.6 error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    /// Contract error code, e.g. `permission_denied`, `not_found`, `invalid_input`.
    pub code: &'static str,
    /// Diagnostic detail; never contains private session content.
    pub detail: String,
}

impl PackageError {
    /// Constructs an error with code and detail.
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// One server event delivery (at-least-once by `event_id`).
#[derive(Clone, Debug)]
pub struct EventDelivery {
    /// Stable idempotency key across redeliveries.
    pub event_id: String,
    /// Event name (`session.opened`, `task.linked`, etc.).
    pub name: String,
    /// ISO-8601 timestamp when the event occurred.
    pub occurred_at: String,
    /// Structured event payload (ids and status only).
    pub payload: Value,
}

/// Entry points invoked by `extension_packages` static dispatch.
pub struct AgentGraph;

impl AgentGraph {
    /// Server handler names exported for `extension_manifest::ModuleExports`.
    pub const HANDLERS: &'static [&'static str] = &["onGraphEvent"];

    /// Processes a single server graph event idempotently after checking visibility.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<bool, PackageError> {
        if host.aborted() {
            return Err(PackageError::new("deactivated", "activation aborted"));
        }
        reducer::ingest_server_event(host, &event).await
    }

    /// Deletes all package-owned storage keys on explicit `delete-data`.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0;
        for prefix in ["lineage/", "prefs/"] {
            let keys = host.storage_list(prefix, 1000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
