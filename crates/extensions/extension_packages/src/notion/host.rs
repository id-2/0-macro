//! Host port for `rox.ext.notion` (D18).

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

/// Host facade over the Rox permission broker, `mcp_client`, and extension storage.
/// NOTE: Block contents are NEVER persisted to extension storage, search index, or cache.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn setting(&self, key: &str) -> Option<Value>;
    fn aborted(&self) -> bool;

    fn check_consent(&self, session_id: Option<&str>) -> bool;
    fn has_permission(&self, capability: &str) -> bool;
    fn connection_state(&self) -> ConnectionState;
    fn drop_session_handle(&self, session_id: &str);
    fn audit(&self, decision: &str, reason: &str, session_id: Option<&str>);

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
