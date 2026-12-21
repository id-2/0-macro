//! The host calls this package uses. The platform adapter implements [`Host`]
//! over the broker, the storage adapter and the `model.complete` host call
//! (contract sections 7, 8, 16, 21.1). Each method is checked by the broker
//! against one capability; a refusal arrives as `PackageError` with its code.

use std::future::Future;

use serde::Deserialize;
use serde_json::Value;

use super::PackageError;

/// A stored value and its revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    /// The value.
    pub value: Value,
    /// Revision for `if_revision`.
    pub revision: u64,
}

/// `sessions.get` result.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionSnapshot {
    /// Session id.
    pub id: String,
    /// Session status, for example `running`, `idle`, `stopped`.
    pub status: String,
}

/// `sessions.plan` result: the latest ACP plan through the projection.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionPlan {
    /// Turn the plan belongs to.
    pub turn: u64,
    /// Plan entries in order.
    pub entries: Vec<SessionPlanEntry>,
}

/// One ACP `PlanEntry`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SessionPlanEntry {
    /// Entry text.
    pub title: String,
    /// ACP status: `pending`, `in_progress`, `completed`.
    pub status: String,
}

/// `model.complete` request. The host picks the session's selected model and
/// bills the session owner (`AiFeature::Extension`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRequest {
    /// Session the call is billed to.
    pub session_id: String,
    /// English prompt.
    pub prompt: String,
    /// Upper bound on response bytes.
    pub max_response_bytes: u32,
    /// Requested in the contract addition of `reports/K3-w2.md` (request C3): a
    /// repeated key within 24 h returns the first answer and bills once.
    pub idempotency_key: String,
}

/// Host facade of one activation. Storage is package data of
/// `(profile_id, package_id)`, `shared` scope.
pub trait Host: Sync {
    /// Host clock in milliseconds since the epoch (injected in tests).
    fn now_ms(&self) -> i64;
    /// Setting value of the install, or the manifest default.
    fn setting(&self, key: &str) -> Option<Value>;
    /// True once the run or call was aborted (disable, revoke, timeout).
    fn aborted(&self) -> bool;

    /// Storage `get`.
    fn storage_get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Stored>, PackageError>> + Send;
    /// Storage `set` with optional `ifRevision`; returns the new revision.
    fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send;
    /// Storage `list` by prefix, sorted.
    fn storage_list(
        &self,
        prefix: &str,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;

    /// `sessions.get` (`sessions.read`). `not_found` when the caller cannot open it.
    fn session_get(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionSnapshot, PackageError>> + Send;
    /// `sessions.plan` (`sessions.read`).
    fn session_plan(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionPlan, PackageError>> + Send;
    /// `model.complete` (`model.call`). Returns the response text.
    fn model_complete(
        &self,
        request: ModelRequest,
    ) -> impl Future<Output = Result<String, PackageError>> + Send;
}
