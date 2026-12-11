//! Server module of `rox.ext.conversation-titles` (dossier D20).
//!
//! Refreshes automatic conversation titles on topic change via `model.call` +
//! `sessions.rename`. Manually edited or explicitly pinned titles are strictly
//! preserved (0 model calls, 0 renames).
//!
//! Adapted from DeepSeek Harness
//! `@deepseek-ai/dsh-experimental-session-titles-bundle` and
//! `@deepseek-ai/dsh-session-title-all-prompts-llm` (MIT, Copyright (c) 2026
//! DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.conversation-titles/NOTICE`.

pub mod host;
pub mod parse;
pub mod prompt;
pub mod retitle;

#[cfg(test)]
mod test;

pub use host::{
    ConversationInfo, Host, ModelFinish, ModelRequest, ModelResponse, Stored, TitleConfig,
    TitleScope, UserPrompt,
};
pub use parse::{normalize_title, parse_model_response, title_from_output};
pub use prompt::{frame_messages, system_prompt};
pub use retitle::{
    RetitleOutcome, TitleMeta, TitleSource, pin_title, retitle_conversation, seed_generated_title,
};

use serde_json::Value;

/// Package id, as in `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.ext.conversation-titles";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version supported for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";

pub const META_PREFIX: &str = "title-meta/";
pub const SEEN_PREFIX: &str = "seen/";

/// A refusal carrying a contract section 6.6 error code and stable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub reason: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, reason: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            reason,
            detail: detail.into(),
        }
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new("invalid_input", "invalid_input", detail)
    }
}

/// One diagnostic finding reported by `diagnose`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticProblem {
    pub code: &'static str,
    pub message_key: &'static str,
}

/// One server event delivery (`session.turn-finished`).
#[derive(Clone, Debug)]
pub struct EventDelivery {
    pub event_id: String,
    pub name: String,
    pub payload: Value,
}

/// One background sweep run (`retitle-sweep`).
#[derive(Clone, Debug)]
pub struct TaskRun {
    pub contribution_id: String,
    pub run_id: String,
}

/// Static server entry points for `crates/extension_packages`.
pub struct ConversationTitles;

impl ConversationTitles {
    /// Server handler names matching `rox-extension.json` (`ModuleExports.server`).
    pub const HANDLERS: &'static [&'static str] = &["onTurnFinished", "runRetitleSweep"];

    /// Handles `session.turn-finished`: refreshes automatic title on topic change,
    /// idempotent by `(sessionId, eventId)`, never touching manual titles.
    pub async fn on_event<H: Host>(
        host: &H,
        event: EventDelivery,
    ) -> Result<RetitleOutcome, PackageError> {
        if event.name != "session.turn-finished" {
            return Ok(RetitleOutcome::Ignored);
        }
        let Some(session_id) = event.payload.get("sessionId").and_then(Value::as_str) else {
            return Ok(RetitleOutcome::Ignored);
        };
        retitle_conversation(host, session_id, Some(&event.event_id), false).await
    }

    /// Background sweep over eligible conversations (never overwrites manual titles).
    pub async fn run_task<H: Host>(host: &H, run: TaskRun) -> Result<usize, PackageError> {
        if run.contribution_id != "retitle-sweep" {
            return Err(PackageError::new(
                "not_found",
                "unknown_task",
                format!("unknown task {}", run.contribution_id),
            ));
        }
        let ids = host.list_candidate_sessions(50).await?;
        let mut renamed = 0usize;
        for session_id in ids {
            match retitle_conversation(host, &session_id, None, false).await {
                Ok(RetitleOutcome::Renamed { .. }) => renamed += 1,
                Ok(_) => {}
                // Background sweep skips individual pinned / oversized conversations cleanly.
                Err(e) if e.reason == "title_pinned" || e.reason == "input_too_large" => {}
                Err(e) => return Err(e),
            }
        }
        Ok(renamed)
    }

    /// Diagnoses capability grants and settings bounds.
    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        let mut problems = Vec::new();
        if !host.has_capability("sessions.read")
            || !host.has_capability("sessions.write")
            || !host.has_capability("model.call")
        {
            problems.push(DiagnosticProblem {
                code: "permission_revoked",
                message_key: "error_permission_denied",
            });
        }
        let cfg = host.config();
        if !(1..=20).contains(&cfg.target_words)
            || !(2..=40).contains(&cfg.target_cjk_characters)
            || !(256..=32_768).contains(&cfg.max_input_bytes)
            || !(8..=128).contains(&cfg.max_output_tokens)
            || !(1_000..=60_000).contains(&cfg.timeout_ms)
            || !(1..=10).contains(&cfg.min_prompts_before_retitle)
        {
            problems.push(DiagnosticProblem {
                code: "invalid_input",
                message_key: "error_invalid_settings",
            });
        }
        problems
    }

    /// Deletes all package-owned metadata (`title-meta/*`, `seen/*`) on delete-data.
    /// Existing conversation titles remain untouched.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0usize;
        for prefix in [META_PREFIX, SEEN_PREFIX] {
            let keys = host.storage_list(prefix, 1000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
