//! Host port for `rox.ext.deepseek-chat-import` (D19).

use std::future::Future;

use serde_json::Value;

use super::PackageError;
use super::conversation::ConvertedConversation;

#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Host facade over Rox chat creation, workspace check, and extension storage.
pub trait Host: Sync {
    fn now_ms(&self) -> i64;
    fn setting(&self, key: &str) -> Option<Value>;
    fn aborted(&self) -> bool;
    fn has_permission(&self, capability: &str) -> bool;

    /// Check that the selected target workspace/project exists and caller can write to it.
    fn workspace_exists(
        &self,
        workspace_id: &str,
    ) -> impl Future<Output = Result<bool, PackageError>> + Send;

    /// Create one Rox chat with historical messages in `workspace_id` and return its new `chat_id`.
    fn create_chat(
        &self,
        workspace_id: &str,
        conversation: &ConvertedConversation,
    ) -> impl Future<Output = Result<String, PackageError>> + Send;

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
