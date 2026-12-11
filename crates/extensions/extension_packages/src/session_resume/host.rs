//! Host port for `rox.agent.session-resume`.

use serde_json::Value;

use crate::session_resume::PackageError;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionState {
    pub session_id: String,
    pub title: String,
    /// True when the latest turn ended interrupted and no new turn is running.
    pub turn_interrupted: bool,
    /// True when an agent is already actively running a turn.
    pub is_running: bool,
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

    /// Reads the session projection if the user has access (`sessions.read`).
    async fn session_state(&self, session_id: &str) -> Result<SessionState, PackageError>;

    /// Sends one continuation prompt into `session_id` with an idempotency key (`sessions.write`).
    async fn send_continuation_prompt(
        &self,
        session_id: &str,
        prompt: &str,
        idempotency_key: &str,
    ) -> Result<(), PackageError>;

    fn has_capability(&self, capability: &str) -> bool;
    fn setting(&self, key: &str) -> Option<Value>;
    fn now_ms(&self) -> u64;
}
