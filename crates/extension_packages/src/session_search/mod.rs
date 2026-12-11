//! Server module of `rox.session-search` (dossier D02).
//!
//! Searches earlier agent sessions strictly within the caller's host-resolved
//! ACL allowlist, builds ACL-filtered autocomplete suggestions, and reads a
//! matched message with a bounded neighbor window. Foreign and missing session
//! identifiers return the exact same `not_found` error so foreign sessions
//! cannot be enumerated or leaked in search hits or suggestions.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-experimental-session-search`
//! and `@deepseek-ai/dsh-tool-session-query` (MIT, Copyright (c) 2026 DeepSeek,
//! rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notices:
//! `extensions/rox.session-search/NOTICE`.

pub mod acl;
pub mod host;
pub mod query;
pub mod tools;

#[cfg(test)]
mod test;

pub use acl::{AccessScope, ResolvedScope, resolve_accessible_scope};
pub use host::{Host, IndexedMessage, IndexedSession, SearchConfig, Stored};
pub use query::{
    EventReadResult, GotoTarget, SearchHit, SearchResponse, Suggestion, read_event_window,
    search_events, search_sessions, suggest_prefixes,
};

use serde_json::Value;

/// Package id, as in `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.session-search";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version supported for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";

/// Hard upper bound on results returned per query.
pub const MAX_RESULTS_HARD_CAP: usize = 100;
/// Maximum neighbor window on each side for `session-event-read`.
pub const MAX_READ_WINDOW: usize = 10;
/// Storage prefix for recent queries.
pub const RECENT_PREFIX: &str = "recent/";
/// Storage prefix for saved search preferences.
pub const PREFS_PREFIX: &str = "prefs/";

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

    /// Uniform `not_found` returned for both missing and foreign sessions.
    pub fn opaque_not_found() -> Self {
        Self::new("not_found", "session or message not found")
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
    pub session_id: Option<String>,
    pub project_id: Option<String>,
    pub input: Value,
}

/// Static server entry points for `crates/extension_packages`.
pub struct SessionSearch;

impl SessionSearch {
    /// Server handler names matching `rox-extension.json` (`ModuleExports.server`).
    pub const HANDLERS: &'static [&'static str] = &[
        "toolSessionSearch",
        "toolSessionEventSearch",
        "toolSessionEventRead",
    ];

    /// Dispatches one readonly search tool call.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "session-search" => tools::session_search(host, &call).await,
            "session-event-search" => tools::session_event_search(host, &call).await,
            "session-event-read" => tools::session_event_read(host, &call).await,
            other => Err(PackageError::new(
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    /// Diagnoses capability grants and settings validity.
    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        let mut problems = Vec::new();
        if !host.has_capability("sessions.read") {
            problems.push(DiagnosticProblem {
                code: "permission_revoked",
                message_key: "error_permission_denied",
            });
        }
        let cfg = host.config();
        if cfg.max_search_results == 0
            || cfg.max_search_results > MAX_RESULTS_HARD_CAP
            || !(1_000..=30_000).contains(&cfg.search_timeout_ms)
            || !(1..=10).contains(&cfg.highlight_context_lines)
        {
            problems.push(DiagnosticProblem {
                code: "invalid_input",
                message_key: "error_invalid_settings",
            });
        }
        problems
    }

    /// Deletes all package-owned storage keys (`recent/*`, `prefs/*`) on delete-data.
    /// Built-in Rox sessions and search indexes are never touched.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0usize;
        for prefix in [RECENT_PREFIX, PREFS_PREFIX] {
            let keys = host.storage_list(prefix, 500).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
