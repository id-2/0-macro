//! Host port for `rox.ext.conversation-titles`.

use crate::conversation_titles::PackageError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;

/// Stored extension state entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Which conversations are eligible for automatic retitling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TitleScope {
    ClassicChats,
    ClassicChatsAndSessions,
}

/// Active extension settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleConfig {
    pub target_words: u32,
    pub target_cjk_characters: u32,
    pub max_input_bytes: usize,
    pub max_output_tokens: u32,
    pub timeout_ms: u32,
    pub scope: TitleScope,
    pub min_prompts_before_retitle: usize,
}

impl Default for TitleConfig {
    fn default() -> Self {
        Self {
            target_words: 5,
            target_cjk_characters: 10,
            max_input_bytes: 4096,
            max_output_tokens: 64,
            timeout_ms: 60_000,
            scope: TitleScope::ClassicChats,
            min_prompts_before_retitle: 2,
        }
    }
}

/// One user prompt message (text only; assistant replies and attachments are excluded).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPrompt {
    pub seq: u64,
    pub text: String,
}

/// Conversation snapshot returned by the host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationInfo {
    pub session_id: String,
    pub title: String,
    /// True when the host knows this title was generated automatically; `false` means manual/user-set.
    pub title_is_generated: bool,
    pub is_classic_chat: bool,
    pub user_prompts: Vec<UserPrompt>,
}

/// Finish reason of one `model.call` completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModelFinish {
    Stop,
    ToolCalls,
    MaxTokens,
}

/// Request sent to `model.call`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelRequest {
    pub session_id: String,
    pub system: String,
    pub input: String,
    pub max_output_tokens: u32,
    pub timeout_ms: u32,
}

/// Response from `model.call`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelResponse {
    pub finish: ModelFinish,
    pub text: String,
    pub has_tool_call: bool,
}

/// Platform adapter port implemented by `extension_packages`.
pub trait Host {
    fn has_capability(&self, capability: &str) -> bool;
    fn config(&self) -> TitleConfig;
    fn now_iso(&self) -> String;

    /// Fetches conversation metadata and user prompts only (never assistant messages or secrets).
    fn get_conversation(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<ConversationInfo, PackageError>>;

    /// Lists candidate session ids owned by the profile for background sweep.
    fn list_candidate_sessions(
        &self,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>>;

    /// Invokes the fast model via Rox `model.call` (`AiFeature::ChatRename` / `Extension`).
    fn model_complete(
        &self,
        request: ModelRequest,
    ) -> impl Future<Output = Result<ModelResponse, PackageError>>;

    /// Renames the conversation via `sessions.rename` (emits `chat_renamed` / session event).
    fn rename_session(
        &self,
        session_id: &str,
        new_title: &str,
    ) -> impl Future<Output = Result<(), PackageError>>;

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
