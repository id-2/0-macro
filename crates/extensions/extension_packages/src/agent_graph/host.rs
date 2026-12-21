//! Host port implemented by the platform adapter for `rox.agent-graph`.

use std::future::Future;

use serde::Deserialize;
use serde_json::Value;

use super::PackageError;

/// A stored value with its optimistic-concurrency revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    /// Stored JSON payload.
    pub value: Value,
    /// Monotonic revision counter.
    pub revision: u64,
}

/// Visible session snapshot returned by `sessions.get` (`sessions.read`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionSnapshot {
    /// Session id.
    pub id: String,
    /// Human-readable session title.
    pub title: String,
    /// Current session status.
    pub status: String,
    /// Optional linked task id.
    pub task_id: Option<String>,
    /// Optional parent session id (`acting_session_id`).
    pub parent_session_id: Option<String>,
}

/// Visible task snapshot returned by `tasks.get` (`tasks.read`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TaskSnapshot {
    /// Task id.
    pub id: String,
    /// Task title.
    pub title: String,
    /// Current task status.
    pub status: String,
}

/// Host calls for one activation of `rox.agent-graph`.
pub trait Host: Sync {
    /// True once activation is aborted by disable, revoke, or timeout.
    fn aborted(&self) -> bool;

    /// Package storage `get`.
    fn storage_get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Stored>, PackageError>> + Send;

    /// Package storage `set`.
    fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send;

    /// Package storage `delete`.
    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// Package storage `list` by prefix.
    fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;

    /// `sessions.get` (`sessions.read`). Returns `not_found` / `forbidden` for hidden sessions.
    fn session_get(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionSnapshot, PackageError>> + Send;

    /// `tasks.get` (`tasks.read`). Returns `not_found` / `forbidden` for hidden tasks.
    fn task_get(
        &self,
        task_id: &str,
    ) -> impl Future<Output = Result<TaskSnapshot, PackageError>> + Send;
}
