//! Server module of `rox.agent.session-collab` (dossier D14).
//!
//! Provides view-only, limited-write, and fork sharing on top of Rox session
//! sharing and `entity_access`:
//! - `View` (view-only) refuses writes (`write_refused`) and forks unless
//!   `allow_fork` is explicitly enabled (`fork_refused`).
//! - `Write` (limited write) allows prompt submission gated by Rox owner approval.
//! - Revocation immediately closes active viewer streams and blocks re-entry.
//! - Every grant, refusal, fork, and revoke writes a sanitized audit record.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-experimental-liveshare` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.agent.session-collab/NOTICE`.

pub mod audit;
pub mod fork;
pub mod host;
pub mod policy;
pub mod shares;

#[cfg(test)]
mod test;

pub use audit::{AuditAction, AuditRow, list_audit, record_audit};
pub use fork::{ForkRequest, ForkResult, fork_shared_session};
pub use host::{CollabConfig, Host, SessionRecord, Stored};
pub use policy::{
    AccessTier, ShareGrant, check_fork_access, check_read_access, check_write_access,
};
pub use shares::{
    GrantRequest, OpenSharedResult, grant_share, list_shares, open_shared_session, revoke_share,
    submit_shared_prompt, update_share,
};

use serde::Deserialize;
use serde_json::{Value, json};

/// Package id, as in `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agent.session-collab";
/// Current release version.
pub const VERSION: &str = "0.1.1";
/// Previous release version supported for rollback.
pub const PREVIOUS_VERSION: &str = "0.1.0";

pub const SHARES_PREFIX: &str = "shares/";
pub const AUDIT_PREFIX: &str = "audit/";
pub const FORKS_PREFIX: &str = "forks/";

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
struct StatusInput {
    session_id: String,
}

/// Static server entry points for `crates/extension_packages`.
pub struct SessionCollab;

impl SessionCollab {
    /// Server handler names matching `rox-extension.json` (`ModuleExports.server`).
    pub const HANDLERS: &'static [&'static str] = &["toolCollabStatus", "onSessionClosed"];

    /// Dispatches readonly `collab-status` tool calls.
    pub async fn call_tool<H: Host>(host: &H, call: ToolCall) -> Result<Value, PackageError> {
        match call.contribution_id.as_str() {
            "collab-status" => {
                if !host.has_capability("sessions.read") {
                    return Err(PackageError::new(
                        "permission_denied",
                        "permission_denied",
                        "sessions.read capability is required",
                    ));
                }
                let input: StatusInput = serde_json::from_value(call.input).map_err(|e| {
                    PackageError::invalid(format!("invalid collab-status input: {e}"))
                })?;
                let session = host.get_session(&input.session_id).await?;
                let is_owner = session.owner_user_id == call.caller_user_id;
                let shares = list_shares(host, &input.session_id).await?;
                let is_viewer = shares
                    .iter()
                    .any(|s| s.grantee_user_id == call.caller_user_id && s.revoked_at.is_none());
                if !is_owner && !is_viewer {
                    return Err(PackageError::new(
                        "not_found",
                        "not_found",
                        "session not found or inaccessible",
                    ));
                }
                let audit_rows = if is_owner {
                    list_audit(host, &input.session_id).await?
                } else {
                    Vec::new()
                };
                let visible_shares: Vec<&ShareGrant> = if is_owner {
                    shares.iter().collect()
                } else {
                    shares
                        .iter()
                        .filter(|s| s.grantee_user_id == call.caller_user_id)
                        .collect()
                };
                Ok(json!({
                    "sessionId": input.session_id,
                    "isOwner": is_owner,
                    "shares": visible_shares,
                    "auditCount": audit_rows.len(),
                }))
            }
            other => Err(PackageError::new(
                "not_found",
                "not_found",
                format!("unknown tool {other}"),
            )),
        }
    }

    /// Handles `session.closed`: immediately closes all active viewer streams for that session.
    pub async fn on_event<H: Host>(host: &H, event: EventDelivery) -> Result<(), PackageError> {
        if event.name != "session.closed" {
            return Ok(());
        }
        let Some(session_id) = event.payload.get("sessionId").and_then(Value::as_str) else {
            return Ok(());
        };
        let shares = list_shares(host, session_id).await?;
        for share in shares {
            if share.revoked_at.is_none() {
                host.close_viewer_streams(session_id, &share.grantee_user_id)
                    .await?;
            }
        }
        Ok(())
    }

    /// Diagnoses capability grants and settings validity.
    pub fn diagnose<H: Host>(host: &H) -> Vec<DiagnosticProblem> {
        let mut problems = Vec::new();
        if !host.has_capability("sessions.read")
            || !host.has_capability("sessions.write")
            || !host.has_capability("sessions.start")
        {
            problems.push(DiagnosticProblem {
                code: "permission_revoked",
                message_key: "error_permission_denied",
            });
        }
        let cfg = host.config();
        if cfg.share_ttl_hours > 720 || !(1..=100).contains(&cfg.max_active_shares) {
            problems.push(DiagnosticProblem {
                code: "invalid_input",
                message_key: "error_invalid_settings",
            });
        }
        problems
    }

    /// Deletes all package-owned storage keys (`shares/*`, `audit/*`, `forks/*`).
    /// Base Rox session sharing and already-forked child sessions remain untouched.
    pub async fn delete_data<H: Host>(host: &H) -> Result<usize, PackageError> {
        let mut deleted = 0usize;
        for prefix in [SHARES_PREFIX, AUDIT_PREFIX, FORKS_PREFIX] {
            let keys = host.storage_list(prefix, 1000).await?;
            for key in keys {
                host.storage_delete(&key).await?;
                deleted += 1;
            }
        }
        Ok(deleted)
    }
}
