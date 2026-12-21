//! Host port implemented by the platform adapter for `rox.agent-session-inspector`.

use std::future::Future;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PackageError;

/// Visible session metadata returned by `sessions.get` (`sessions.read`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionSnapshot {
    pub id: String,
    pub title: String,
    pub status: String,
}

/// Raw or semi-projected event record supplied by the host projection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawEvent {
    pub event_id: String,
    pub turn: u64,
    pub step: u64,
    pub event_type: String,
    pub at: String,
    pub tool_name: Option<String>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub error: Option<String>,
    pub duration_ms: Option<u64>,
    pub model_time_ms: Option<u64>,
    pub tool_time_ms: Option<u64>,
    pub first_token_ms: Option<u64>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    #[serde(default)]
    pub extra: Option<Value>,
}

/// Host facade for one activation of `rox.agent-session-inspector`.
pub trait Host: Sync {
    fn aborted(&self) -> bool;

    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>> + Send;
    fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;

    /// `sessions.get` (`sessions.read`). Returns `forbidden` or `not_found` for foreign sessions.
    fn session_get(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionSnapshot, PackageError>> + Send;

    /// Reads projected events for an already-authorized session.
    fn session_events(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<Vec<RawEvent>, PackageError>> + Send;
}
