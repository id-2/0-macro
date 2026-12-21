//! Host port for `rox.subagent-claude-code`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use crate::subagent_claude_code::PackageError;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub session_id: String,
    pub working_directory: String,
    pub machine_id: Option<String>,
    pub allow_permission_bypass: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCliRequest {
    pub delegation_id: String,
    pub acting_session_id: String,
    pub tool_id: String,
    pub executable_path: String,
    pub argv: Vec<String>,
    pub cwd: String,
    pub env: BTreeMap<String, String>,
    pub prompt: String,
    pub dispose_grace_ms: u32,
}

/// Kind of structured, stderr-free stream event surfaced from `roxd` CLI output.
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

/// Outcome returned by the `provider-cli` (`claude`) executor adapter.
/// Note: child stderr stays strictly inside executor logs and is NEVER
/// surfaced in `stdout_lines` or tool results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCliOutcome {
    pub pid: u32,
    pub stdout_lines: Vec<String>,
    pub exit_code: Option<i32>,
    pub signal: Option<String>,
    pub cancelled: bool,
    pub auth_failed: bool,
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
    fn base_env(&self) -> BTreeMap<String, String>;

    async fn run_provider_cli(
        &self,
        request: ProviderCliRequest,
    ) -> Result<ProviderCliOutcome, PackageError>;
    async fn cancel_provider_cli(&self, delegation_id: &str) -> Result<bool, PackageError>;
    async fn active_delegations(&self) -> Result<Vec<String>, PackageError>;

    /// Optional live stream callback for `roxd` streaming consumers.
    async fn emit_stream_event(
        &self,
        _delegation_id: &str,
        _event: &ProviderStreamEvent,
    ) -> Result<(), PackageError> {
        Ok(())
    }

    fn setting(&self, key: &str) -> Option<Value>;
    fn now_ms(&self) -> u64;
}
