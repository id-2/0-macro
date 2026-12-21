//! Host port implemented by the platform adapter for `rox.agent-traces`.

use std::future::Future;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PackageError;

/// A stored value with its optimistic-concurrency revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Visible session metadata returned by `sessions.get`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionSnapshot {
    pub id: String,
    pub title: String,
    pub status: String,
}

/// One projected journal entry (Contract v0.1 §19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalEntry {
    pub entry_id: String,
    pub at_ms: i64,
    pub turn: u64,
    pub kind: String,
    pub tool_call_id: Option<String>,
    pub parent_tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub status: Option<String>,
    pub text: Option<String>,
    pub error: Option<String>,
    pub exit_code: Option<i32>,
    pub background: bool,
}

/// Host facade for one activation of `rox.agent-traces`.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn aborted(&self) -> bool;
    fn setting(&self, key: &str) -> Option<Value>;
    fn has_network_connect(&self) -> bool;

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

    fn session_get(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionSnapshot, PackageError>> + Send;
    fn session_journal(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<Vec<JournalEntry>, PackageError>> + Send;

    /// Optional OTLP/HTTP export through the host egress broker (`network.connect`).
    fn post_otlp(
        &self,
        endpoint: &str,
        payload: Value,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;
}
