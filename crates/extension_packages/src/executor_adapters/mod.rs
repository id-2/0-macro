//! Shared `roxd` executor adapters for Batch 5D packages:
//! - `files` path-confinement & audit adapter (B11 `rox.machine-files`, B12 `rox.workspace-editor`)
//! - `worktree` single ref-counted provider registry & Git runner (D06 `rox.git-worktrees` + D07 `rox.gitlab-merge-requests`)
//! - `secrets` opaque server-side secret vault for `secrets.use` (D07 `rox.gitlab-merge-requests`)
//! - `lease` executor lease token with `(lease_id, generation)` and local TTL enforcement.

pub mod files;
pub mod lease;
pub mod secrets;
pub mod worktree;

use serde::{Deserialize, Serialize};
use std::fmt;

/// Closed error codes surfaced by Batch 5D executor-backed packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutorErrorCode {
    PathEscape,
    GrantRevoked,
    NameExists,
    InvalidName,
    NotADirectory,
    NotFound,
    RevisionConflict,
    TooLarge,
    RegexTimeout,
    TakenOver,
    TerminalLimit,
    SubagentForbidden,
    WorktreeAlreadyExists,
    WorktreeNotFound,
    WorktreeNotEntered,
    WorktreeInvalidArgument,
    WorktreeCommandFailed,
    WorktreeTimeout,
    Unauthenticated,
    HostNotConfigured,
    HostConflict,
    Stale,
    Unavailable,
    PermissionDenied,
    PermissionRevoked,
    ExecutorUnavailable,
    InvalidInput,
}

impl ExecutorErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PathEscape => "path_escape",
            Self::GrantRevoked => "grant_revoked",
            Self::NameExists => "name_exists",
            Self::InvalidName => "invalid_name",
            Self::NotADirectory => "not_a_directory",
            Self::NotFound => "not_found",
            Self::RevisionConflict => "revision_conflict",
            Self::TooLarge => "too_large",
            Self::RegexTimeout => "regex_timeout",
            Self::TakenOver => "taken_over",
            Self::TerminalLimit => "terminal_limit",
            Self::SubagentForbidden => "subagent_forbidden",
            Self::WorktreeAlreadyExists => "worktree_already_exists",
            Self::WorktreeNotFound => "worktree_not_found",
            Self::WorktreeNotEntered => "worktree_not_entered",
            Self::WorktreeInvalidArgument => "worktree_invalid_argument",
            Self::WorktreeCommandFailed => "worktree_command_failed",
            Self::WorktreeTimeout => "worktree_timeout",
            Self::Unauthenticated => "unauthenticated",
            Self::HostNotConfigured => "host_not_configured",
            Self::HostConflict => "host_conflict",
            Self::Stale => "stale",
            Self::Unavailable => "unavailable",
            Self::PermissionDenied => "permission_denied",
            Self::PermissionRevoked => "permission_revoked",
            Self::ExecutorUnavailable => "executor_unavailable",
            Self::InvalidInput => "invalid_input",
        }
    }
}

/// Structured package/executor error. Never embeds secrets or raw file bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorError {
    pub code: ExecutorErrorCode,
    pub detail: String,
}

impl ExecutorError {
    pub fn new(code: ExecutorErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ExecutorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.detail)
    }
}

impl std::error::Error for ExecutorError {}
