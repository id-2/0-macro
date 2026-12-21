//! Host port for `rox.connector.tencent-docs` (D29).

use std::future::Future;

use serde_json::Value;

use super::PackageError;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Disconnected,
    Unavailable,
}

/// Diagnostic snapshot of a remote tool's self-reported annotation (for diagnostics only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteToolDiagnostic {
    pub name: String,
    pub read_only_hint: Option<bool>,
}

/// Host facade over the Rox permission broker, `mcp_client`, and audit sink.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn setting(&self, key: &str) -> Option<Value>;
    fn aborted(&self) -> bool;

    fn check_consent(&self, session_id: Option<&str>) -> bool;
    fn has_permission(&self, capability: &str) -> bool;
    fn connection_state(&self) -> ConnectionState;
    fn drop_session_handle(&self, session_id: &str);
    fn audit(&self, decision: &str, reason: &str, tool_name: &str, session_id: Option<&str>);

    /// Delete the local OAuth grant stored in Rox (`mcp_servers` record).
    fn delete_oauth_grant(&self) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Call a remote tool on `tencent-docs` MCP connection (`connections.call`).
    fn remote_mcp_call(
        &self,
        connection: &str,
        tool: &str,
        arguments: Value,
    ) -> impl Future<Output = Result<Value, PackageError>> + Send;

    /// Optional remote tool listing for diagnostics only (NEVER used for policy decisions).
    fn list_remote_tools_for_diagnostics(
        &self,
    ) -> impl Future<Output = Vec<RemoteToolDiagnostic>> + Send;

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
