//! Host port for `rox.ralph-loops`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ralph_loops::PackageError;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub session_id: String,
    pub agent_id: String,
}

/// Request to start one isolated fresh subagent session for a single Ralph round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSessionRequest {
    /// Parent session bound as `acting_session_id` in Rox lineage.
    pub acting_session_id: String,
    /// Agent id to run for this round (defaults to parent session's agent).
    pub agent_id: String,
    /// Deterministic idempotency key `<runId>:round:<n>`.
    pub idempotency_key: String,
    /// Self-contained round prompt containing ONLY the immutable objective,
    /// round counter, and bounded previous report (NEVER parent conversation).
    pub instructions: String,
    /// Tools explicitly hidden from the round session (prevents nested Ralph loops).
    pub hidden_tools: Vec<String>,
    /// Tools exposed to the round session (`["ralph-report"]`).
    pub exposed_tools: Vec<String>,
}

/// Outcome of running one fresh round session.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundSessionOutcome {
    /// Distinct session id created for this round.
    pub session_id: String,
    /// Raw JSON submitted by the round worker via `ralph-report`, or `None` if it ended without reporting.
    pub submitted_report: Option<Value>,
    /// Whether the round was stopped early by caller cancellation.
    pub stopped: bool,
}

#[allow(async_fn_in_trait)]
pub trait Host {
    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError>;
    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<u64, PackageError>;
    async fn storage_delete(&self, key: &str) -> Result<(), PackageError>;
    async fn storage_list(&self, prefix: &str, limit: usize) -> Result<Vec<String>, PackageError>;

    async fn session_info(&self, session_id: &str) -> Result<SessionInfo, PackageError>;
    fn has_capability(&self, capability: &str) -> bool;

    /// Creates and executes one fresh isolated agent session for a Ralph round.
    async fn run_round_session(
        &self,
        request: RoundSessionRequest,
    ) -> Result<RoundSessionOutcome, PackageError>;

    /// Stops a running round session owned by this loop.
    async fn stop_session(&self, session_id: &str) -> Result<bool, PackageError>;

    /// Checks whether the caller has requested early stop for `run_id`.
    async fn is_stop_requested(&self, run_id: &str) -> Result<bool, PackageError>;

    /// Reads a setting by kebab-case key.
    fn setting(&self, key: &str) -> Option<Value>;

    /// Current timestamp in milliseconds.
    fn now_ms(&self) -> u64;
}
