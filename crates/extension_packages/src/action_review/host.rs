//! Host port for `rox.agent.action-review`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::action_review::PackageError;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Host gate verdict established by Rox policy (`NativeToolGate` / egress policy).
/// An extension advisor can NEVER upgrade `Refuse` to `Run` or `Prompt`, and can
/// NEVER upgrade `Prompt` to `Run`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostVerdict {
    Run,
    Prompt,
    Refuse,
}

/// Tool side-effect class reported by Rox.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolEffectClass {
    ReadOnly,
    Write,
    External,
    Destructive,
}

/// Pending tool call inspected before execution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingToolCall {
    pub call_id: String,
    pub session_id: String,
    pub tool_name: String,
    pub effect_class: ToolEffectClass,
    pub arguments: Value,
    pub user_request: String,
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

    async fn session_exists(&self, session_id: &str) -> Result<bool, PackageError>;
    fn has_capability(&self, capability: &str) -> bool;

    /// Calls the Rox model gateway with the review prompt.
    async fn model_complete(
        &self,
        session_id: &str,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, PackageError>;

    /// Cancels all in-flight review requests owned by this package on disable.
    async fn cancel_inflight_reviews(&self) -> Result<usize, PackageError>;

    fn setting(&self, key: &str) -> Option<Value>;
    fn now_ms(&self) -> u64;
}
