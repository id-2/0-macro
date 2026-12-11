//! Host port for `rox.connections.manager` (D15).

use std::future::Future;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PackageError;
use super::form::{AddressPolicy, AuthKind};

/// Stored extension key-value entry with optimistic revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// One row in the core `mcp_servers` store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerRow {
    pub server_name: String,
    pub url: String,
    pub auth: AuthKind,
    pub enabled: bool,
    pub authenticated: bool,
    pub has_oauth_grant: bool,
    pub revision: u64,
}

/// One connected app (e.g. Pipedream / built-in integration) shown in the unified list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedAppRow {
    pub slug: String,
    pub display_name: String,
    pub connected: bool,
}

/// One tool returned by probing an MCP server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbedTool {
    pub name: String,
    pub description: String,
    pub read_only_hint: Option<bool>,
}

/// Host facade implemented by the platform broker over `crates/mcp_client`,
/// `crates/mcp_select`, and extension storage.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn setting(&self, key: &str) -> Option<Value>;
    fn aborted(&self) -> bool;
    fn address_policy(&self) -> AddressPolicy;
    fn has_permission(&self, capability: &str) -> bool;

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

    /// List core `mcp_servers` rows for the caller (`connections.manage`).
    fn list_mcp_servers(
        &self,
    ) -> impl Future<Output = Result<Vec<McpServerRow>, PackageError>> + Send;
    /// List connected apps for unified display (`connections.manage`).
    fn list_connected_apps(
        &self,
    ) -> impl Future<Output = Result<Vec<ConnectedAppRow>, PackageError>> + Send;
    /// Save or update a server row with optimistic revision check.
    fn save_mcp_server(
        &self,
        row: McpServerRow,
        expected_revision: Option<u64>,
    ) -> impl Future<Output = Result<McpServerRow, PackageError>> + Send;
    /// Toggle `enabled` on an existing server row; disabling removes its tools from the agent list.
    fn set_mcp_server_enabled(
        &self,
        server_name: &str,
        enabled: bool,
    ) -> impl Future<Output = Result<McpServerRow, PackageError>> + Send;
    /// Delete a server row and its OAuth grant (`DELETE /mcp/servers`).
    fn remove_mcp_server(
        &self,
        server_name: &str,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Probe an MCP server (`initialize` + `tools/list`) through guarded HTTP.
    fn probe_mcp_server(
        &self,
        url: &str,
    ) -> impl Future<Output = Result<Vec<ProbedTool>, PackageError>> + Send;
    /// Invoke a tool on an enabled MCP server (`tools/call`).
    fn call_mcp_tool(
        &self,
        server_name: &str,
        tool_name: &str,
        arguments: Value,
    ) -> impl Future<Output = Result<Value, PackageError>> + Send;
}
