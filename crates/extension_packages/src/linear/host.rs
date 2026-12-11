//! Host port for `rox.ext.linear` (D17).

use std::future::Future;

use serde_json::Value;

use super::PackageError;

/// Stored extension key-value entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Connection state of the core Linear MCP server (`https://mcp.linear.app/mcp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Disconnected,
    AdminApprovalRequired,
    Unavailable,
}

/// Host facade over the Rox permission broker, `mcp_client`, and audit sink.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn setting(&self, key: &str) -> Option<Value>;
    fn aborted(&self) -> bool;

    /// Live per-call consent verification (CONTRACT §8 + D17 negative test):
    /// MUST check current consent state on EVERY tool call, even for sessions
    /// opened before consent was revoked.
    fn check_consent(&self, session_id: Option<&str>) -> bool;

    /// Check whether a capability is currently granted.
    fn has_permission(&self, capability: &str) -> bool;

    /// Current connection status of the `linear` remote MCP server.
    fn connection_state(&self) -> ConnectionState;

    /// Drop any cached per-session MCP handle immediately on consent revocation or session close.
    fn drop_session_handle(&self, session_id: &str);

    /// Record an audit entry (e.g. `decision = "deny"` on revoked consent).
    fn audit(&self, decision: &str, reason: &str, session_id: Option<&str>);

    /// Call an allowlisted tool on the `linear` remote MCP connection (`connections.call`).
    fn remote_mcp_call(
        &self,
        connection: &str,
        tool: &str,
        arguments: Value,
    ) -> impl Future<Output = Result<Value, PackageError>> + Send;

    fn storage_get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Stored>, PackageError>> + Send;
    fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send;
    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>> + Send;
    fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;
}
