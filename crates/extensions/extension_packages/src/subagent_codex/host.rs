//! Host port for `rox.subagent-codex`.
//!
//! Every effect goes through [`Host`]. The module never spawns an OS process
//! directly, never reads a secret, and never grants the delegated CLI any Rox
//! token, Rox API key, or Rox MCP server.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use crate::subagent_codex::PackageError;

/// One stored value with its optimistic-concurrency revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Session visibility check result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub session_id: String,
    pub working_directory: String,
    pub machine_id: Option<String>,
    pub allow_permission_bypass: bool,
}

/// Request handed to the `provider-cli` executor adapter (`codex`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCliRequest {
    /// Delegation id used as the cancellation and lineage handle.
    pub delegation_id: String,
    /// Parent session id bound as `acting_session_id` in Rox lineage.
    pub acting_session_id: String,
    /// Allowlisted tool identifier (`"codex"`).
    pub tool_id: String,
    /// Configured executable path (basename verified against allowlist).
    pub executable_path: String,
    /// Fixed argument vector (`["app-server", "--stdio"]`).
    pub argv: Vec<String>,
    /// Working directory inherited from the calling session.
    pub cwd: String,
    /// Sanitized environment (all secret/Rox variables stripped).
    pub env: BTreeMap<String, String>,
    /// Line-delimited JSON-RPC messages sent to stdin of `codex app-server --stdio`.
    pub stdin_frames: Vec<String>,
    /// Grace window before forced kill on cancellation.
    pub dispose_grace_ms: u32,
}

/// Kind of structured, stderr-free stream event surfaced from `roxd` app-server output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderStreamKind {
    Init,
    Message,
    Tool,
    Approval,
    Result,
    Status,
}

/// One bounded stream log entry for live UI rendering (zero stderr, zero secrets).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStreamEvent {
    pub seq: u64,
    pub kind: ProviderStreamKind,
    pub text: String,
    pub phase: Option<String>,
    pub at_ms: u64,
}

/// Outcome returned by the `provider-cli` executor adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCliOutcome {
    /// Distinct child process identifier assigned by the executor.
    pub pid: u32,
    /// Line-delimited JSON-RPC frames received from stdout.
    pub stdout_frames: Vec<String>,
    /// Exit code if the child terminated normally.
    pub exit_code: Option<i32>,
    /// POSIX signal name if terminated by signal.
    pub signal: Option<String>,
    /// Whether this delegation was explicitly cancelled by the caller.
    pub cancelled: bool,
    /// Optional HTTP status surfaced by transport diagnostics.
    pub http_status: Option<u16>,
    /// Raw child stderr stays in executor logs and MUST NOT enter the session.
    pub stderr_logged_bytes: usize,
}

/// Trait implemented by an attached `roxd` provider CLI executor or test double.
#[allow(async_fn_in_trait)]
pub trait ProviderCliExecutor {
    async fn run(&self, request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError>;
    async fn cancel(&self, delegation_id: &str) -> Result<bool, PackageError>;
}

/// Honest detached fallback used when no `roxd` executor is attached.
#[derive(Clone, Copy, Debug, Default)]
pub struct DetachedProviderCliExecutor;

impl ProviderCliExecutor for DetachedProviderCliExecutor {
    async fn run(&self, _request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError> {
        Err(PackageError::new(
            "EXECUTOR_UNAVAILABLE",
            "no roxd provider-cli executor attached",
        ))
    }

    async fn cancel(&self, _delegation_id: &str) -> Result<bool, PackageError> {
        Ok(false)
    }
}

/// Port implemented by the Rox extension host / `provider-cli` broker.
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

    /// Verifies that the caller can access `session_id` and returns its machine binding.
    async fn session_info(&self, session_id: &str) -> Result<SessionInfo, PackageError>;

    /// Checks whether a capability is currently granted to this package installation.
    fn has_capability(&self, capability: &str) -> bool;

    /// Returns the raw machine environment before sanitization.
    fn base_env(&self) -> BTreeMap<String, String>;

    /// Executes one allowlisted `provider-cli` (`codex`) run on the session's machine.
    /// Stderr MUST be routed only to executor logs, never returned as session text.
    async fn run_provider_cli(
        &self,
        request: ProviderCliRequest,
    ) -> Result<ProviderCliOutcome, PackageError>;

    /// Cancels ONLY the delegated process identified by `delegation_id`.
    /// Neighboring processes of the parent session MUST remain untouched.
    async fn cancel_provider_cli(&self, delegation_id: &str) -> Result<bool, PackageError>;

    /// Lists currently active delegation ids belonging to this package.
    async fn active_delegations(&self) -> Result<Vec<String>, PackageError>;

    /// Optional live stream callback for `roxd` streaming consumers.
    async fn emit_stream_event(
        &self,
        _delegation_id: &str,
        _event: &ProviderStreamEvent,
    ) -> Result<(), PackageError> {
        Ok(())
    }

    /// Reads one manifest setting by kebab-case key.
    fn setting(&self, key: &str) -> Option<Value>;

    /// Current Unix timestamp in milliseconds.
    fn now_ms(&self) -> u64;
}
