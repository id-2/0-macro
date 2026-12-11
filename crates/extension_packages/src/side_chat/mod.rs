//! Server module of `rox.side-chat` (dossier D03).
//!
//! Implements `/side` branching from a chosen (or latest completed) message of a
//! conversation/session into an independent side branch beside the main dialog.
//! The main conversation is never modified; the child records a backlink to
//! `(source_id, branch_message_id)`.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-client-ui-sidechat` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.side-chat/NOTICE`.

pub mod fork;
pub mod host;
pub mod projection;
pub mod title;

#[cfg(test)]
mod test;

pub use fork::{BranchRequest, BranchResult, fork_side_conversation, reply_in_side_branch};
pub use host::{
    ConversationMessage, ConversationOrigin, ConversationSnapshot, CreateChildRequest, Host,
    SideChatConfig, Stored,
};
pub use projection::{SideLink, child_backlink, list_side_links, record_side_link};
pub use title::{increased_fork_title, incremented_title};

use serde::Deserialize;
use serde_json::Value;

/// Package id, as in `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.side-chat";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version supported for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";

pub const LINKS_PREFIX: &str = "links/";
pub const CHILD_PREFIX: &str = "child/";
pub const OP_PREFIX: &str = "op/";

/// A refusal carrying a contract section 6.6 error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new("invalid_input", detail)
    }
}

/// One diagnostic finding reported by `diagnose`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticProblem {
    pub code: &'static str,
    pub message_key: &'static str,
}

/// One agent tool call after host authorization.
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub contribution_id: String,
    pub call_id: String,
    pub caller_user_id: String,
    pub input: Value,
}

/// One server event delivery.
#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SideBranchInput {
    source_session_id: String,
    branch_message_id: Option<String>,
    operation_id: Option<String>,
}

/// Static server entry points for `crates/extension_packages`.
pub struct SideChat;

impl SideChat {
    /// Server handler names matching `rox-extension.json` (`ModuleExports.server`).
    pub const HANDLERS: &'static [&'static str] = &["toolSideBranch", "onSessionClosed"];

    /// Dispatches `side-branch` tool calls.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "side-branch" => {
                let input: SideBranchInput = serde_json::from_value(call.input).map_err(|e| {
                    PackageError::invalid(format!("invalid side-branch input: {e}"))
                })?;
                let res = fork_side_conversation(
                    host,
                    BranchRequest {
                        caller_user_id: call.caller_user_id,
                        source_session_id: input.source_session_id,
                        branch_message_id: input.branch_message_id,
                        operation_id: input.operation_id.unwrap_or(call.call_id),
                    },
                )
                .await?;
                serde_json::to_value(res).map_err(|e| {
                    PackageError::new("host_unavailable", format!("serialize failed: {e}"))
                })
            }
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    /// Handles `session.closed`: records closed state in link metadata without deleting history.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<(), PackageError> {
        if event.name != "session.closed" {
            return Ok(());
        }
        let Some(child_id) = event.payload.get("sessionId").and_then(Value::as_str) else {
            return Ok(());
        };
        if let Some(mut link) = child_backlink(host, child_id).await? {
            link.closed = true;
            record_side_link(host, &link).await?;
        }
        Ok(())
    }

    /// Diagnoses capability grants and settings bounds.
    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        let mut problems = Vec::new();
        if !host.has_capability("sessions.read") || !host.has_capability("sessions.start") {
            problems.push(DiagnosticProblem {
                code: "permission_revoked",
                message_key: "error_permission_denied",
            });
        }
        let cfg = host.config();
        if !(1..=25).contains(&cfg.list_visible_rows)
            || !(1..=100).contains(&cfg.max_links_per_source)
        {
            problems.push(DiagnosticProblem {
                code: "invalid_input",
                message_key: "error_invalid_settings",
            });
        }
        problems
    }

    /// Removes all extension-owned link projections and idempotency keys on delete-data.
    /// Existing side conversations remain intact as regular Rox conversations.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0usize;
        for prefix in [LINKS_PREFIX, CHILD_PREFIX, OP_PREFIX] {
            let keys = host.storage_list(prefix, 500).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
