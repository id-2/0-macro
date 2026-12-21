//! Host port for `rox.side-chat`.

use crate::side_chat::PackageError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;

/// Stored extension state entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Active extension settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideChatConfig {
    pub list_visible_rows: usize,
    pub auto_focus_side: bool,
    pub max_links_per_source: usize,
}

impl Default for SideChatConfig {
    fn default() -> Self {
        Self {
            list_visible_rows: 5,
            auto_focus_side: true,
            max_links_per_source: 50,
        }
    }
}

/// Origin of a conversation/session; `Side` and `Subagent` cannot start another side branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConversationOrigin {
    Main,
    Side,
    Subagent,
}

/// One message in a conversation history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessage {
    pub message_id: String,
    pub role: String,
    pub text: String,
    pub completed: bool,
}

/// Snapshot of a conversation visible to an authorized caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSnapshot {
    pub session_id: String,
    pub owner_user_id: String,
    pub title: String,
    pub origin: ConversationOrigin,
    pub updated_at: String,
    pub messages: Vec<ConversationMessage>,
    pub queued_inputs: Vec<String>,
}

/// Request sent to the host to create a new side conversation with a copied message prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateChildRequest {
    pub owner_user_id: String,
    pub source_session_id: String,
    pub branch_message_id: String,
    pub title: String,
    pub inherited_messages: Vec<ConversationMessage>,
    pub operation_id: String,
}

/// Platform adapter port implemented by `extension_packages`.
pub trait Host {
    fn has_capability(&self, capability: &str) -> bool;
    fn config(&self) -> SideChatConfig;
    fn now_iso(&self) -> String;

    /// Fetches a conversation only if `caller_user_id` holds view access; returns `forbidden` otherwise.
    fn get_conversation(
        &self,
        caller_user_id: &str,
        session_id: &str,
    ) -> impl Future<Output = Result<ConversationSnapshot, PackageError>>;

    /// Lists titles of conversations visible to `caller_user_id` so the new side title is unique.
    fn list_titles(
        &self,
        caller_user_id: &str,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>>;

    /// Creates the child conversation with `origin = Side`, empty input queue, and the copied prefix.
    /// Must NEVER mutate the source conversation.
    fn create_side_conversation(
        &self,
        request: CreateChildRequest,
    ) -> impl Future<Output = Result<ConversationSnapshot, PackageError>>;

    /// Appends a reply message to a conversation owned/writable by `caller_user_id`.
    fn append_message(
        &self,
        caller_user_id: &str,
        session_id: &str,
        text: &str,
    ) -> impl Future<Output = Result<ConversationMessage, PackageError>>;

    fn storage_get(&self, key: &str) -> impl Future<Output = Result<Option<Stored>, PackageError>>;
    fn storage_set(
        &self,
        key: &str,
        value: Value,
    ) -> impl Future<Output = Result<u64, PackageError>>;
    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>>;
    fn storage_list(
        &self,
        prefix: &str,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>>;
}
