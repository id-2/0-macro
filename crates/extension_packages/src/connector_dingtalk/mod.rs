//! Server module for D28 `rox.connector.dingtalk` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-dingtalk` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Reads DingTalk work schedules through `dws` (`provider-cli`) using `--readonly`
//! status checks, strictly profile-scoped sign-out (`--profile <corp_id>:<user_id>`),
//! and a terminal `auth_denied` rule: authorization failure NEVER triggers retry,
//! write, or silent `auth login`.

pub mod previous;
#[cfg(test)]
mod test;

use crate::provider_cli::{
    AuditRecord, CliBinaryStatus, CliExecError, CliExecutor, CliRunRequest, CliToolKind,
    DEFAULT_TIMEOUT_MS, ExecutionMode, is_allowed_auth_url, is_safe_arg,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.connector.dingtalk";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const ALLOWED_AUTH_HOSTS: &[&str] = &["login.dingtalk.com"];
pub const SERVER_HANDLERS: &[&str] = &["toolRun", "cliAdapter", "onSessionClosed"];

const INCONCLUSIVE_REASONS: &[&str] = &[
    "local_state_requires_repair",
    "local_state_unreadable",
    "ciphertext_key_mismatch",
    "dek_missing",
    "keychain_unavailable",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum DingtalkAccountState {
    Unchecked,
    NotInstalled,
    SignedOut,
    Unverified,
    Connected {
        user_name: Option<String>,
        corp_name: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DingtalkSettings {
    pub bin_dir: Option<String>,
    pub allow_changes: bool,
    pub command_timeout_ms: u32,
}

impl Default for DingtalkSettings {
    fn default() -> Self {
        Self {
            bin_dir: None,
            allow_changes: false,
            command_timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DingtalkAction {
    #[serde(rename = "calendar.list")]
    CalendarList { date: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleEvent {
    pub id: String,
    pub summary: String,
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DingtalkScheduleResult {
    pub date: String,
    pub events: Vec<ScheduleEvent>,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DingtalkError {
    pub code: String,
    pub message_key: String,
}

impl DingtalkError {
    fn new(code: impl Into<String>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_key: message_key.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawDwsStatus {
    authenticated: bool,
    reason: Option<String>,
    user_name: Option<String>,
    corp_name: Option<String>,
    corp_id: Option<String>,
    user_id: Option<String>,
}

/// Parses `dws auth status --readonly --format json` and extracts the optional
/// `<corp_id>:<user_id>` profile selector (kept host-side only).
pub fn parse_dws_status(
    exit_code: i32,
    stdout: &str,
) -> Result<(DingtalkAccountState, Option<String>), DingtalkError> {
    if exit_code != 0 {
        return Err(DingtalkError::new("command_failed", "error_command_failed"));
    }
    let status: RawDwsStatus = serde_json::from_str(stdout)
        .map_err(|_| DingtalkError::new("unknown_status", "error_unverified"))?;
    if !status.authenticated {
        let is_inconclusive = status
            .reason
            .as_deref()
            .is_some_and(|r| INCONCLUSIVE_REASONS.contains(&r));
        let state = if is_inconclusive {
            DingtalkAccountState::Unverified
        } else {
            DingtalkAccountState::SignedOut
        };
        return Ok((state, None));
    }
    let profile = match (status.corp_id, status.user_id) {
        (Some(c), Some(u)) if !c.is_empty() && !u.is_empty() => Some(format!("{c}:{u}")),
        _ => None,
    };
    Ok((
        DingtalkAccountState::Connected {
            user_name: status.user_name,
            corp_name: status.corp_name,
        },
        profile,
    ))
}

pub fn validate_dingtalk_auth_url(url: &str) -> bool {
    is_allowed_auth_url(url, ALLOWED_AUTH_HOSTS)
}

fn is_valid_iso_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
}

/// Host service for D28 `rox.connector.dingtalk`.
pub struct DingtalkConnectorService {
    executor: Arc<dyn CliExecutor>,
    settings: DingtalkSettings,
    enabled: bool,
    account: DingtalkAccountState,
    /// `<corp_id>:<user_id>` kept host-side so sign-out never targets an entire organization.
    signed_in_profile: Option<String>,
    audit: Vec<AuditRecord>,
}

impl DingtalkConnectorService {
    pub fn new(executor: Arc<dyn CliExecutor>, settings: DingtalkSettings) -> Self {
        Self {
            executor,
            settings,
            enabled: true,
            account: DingtalkAccountState::Unchecked,
            signed_in_profile: None,
            audit: Vec::new(),
        }
    }

    pub fn account(&self) -> &DingtalkAccountState {
        &self.account
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    /// Runs `dws auth status --readonly --format json` (read-only: never writes `~/.dws`).
    pub fn check_account(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<DingtalkAccountState, DingtalkError> {
        if !self.enabled {
            return Err(DingtalkError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::Dws,
                operation: "auth-status".to_owned(),
                argv: vec![
                    "auth".to_owned(),
                    "status".to_owned(),
                    "--readonly".to_owned(),
                    "--format".to_owned(),
                    "json".to_owned(),
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-status", e))?;

        let (state, profile) = parse_dws_status(res.exit_code, &res.stdout)?;
        self.account = state.clone();
        self.signed_in_profile = profile;
        self.record_audit(operation_id, "auth.check", "ok", "checked");
        Ok(state)
    }

    /// Signs out ONLY the exact `<corp_id>:<user_id>` profile; refuses when either ID is absent.
    pub fn sign_out(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<DingtalkAccountState, DingtalkError> {
        if !self.enabled {
            return Err(DingtalkError::new("deactivated", "error_revoked"));
        }
        let Some(profile) = self.signed_in_profile.clone() else {
            self.record_audit(operation_id, "auth.logout", "denied", "missing_profile_ids");
            return Err(DingtalkError::new("missing_profile", "error_signed_out"));
        };
        self.ensure_binary(operation_id)?;
        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::Dws,
                operation: "auth-logout".to_owned(),
                argv: vec![
                    "auth".to_owned(),
                    "logout".to_owned(),
                    "--profile".to_owned(),
                    profile,
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id: session_id.clone(),
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-logout", e))?;
        if res.exit_code != 0 {
            return Err(DingtalkError::new("command_failed", "error_command_failed"));
        }
        self.signed_in_profile = None;
        self.check_account(operation_id, session_id)
    }

    /// Reads DingTalk schedule for `date`.
    /// Terminal auth rule: if `authenticated == false` or CLI reports auth failure,
    /// returns `error_auth_denied` immediately with ZERO retries, ZERO writes, and
    /// ZERO silent `auth login` invocations.
    pub fn run_action(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
        action: DingtalkAction,
    ) -> Result<DingtalkScheduleResult, DingtalkError> {
        if !self.enabled {
            return Err(DingtalkError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;

        // Exactly 1 status call; if not connected, STOP immediately (no retry, no auth login).
        let status = self.check_account(operation_id, session_id.clone())?;
        if !matches!(status, DingtalkAccountState::Connected { .. }) {
            self.record_audit(operation_id, "calendar.list", "denied", "auth_denied");
            return Err(DingtalkError::new("auth_denied", "error_auth_denied"));
        }

        let DingtalkAction::CalendarList { date } = action;
        if !is_safe_arg(&date, 32) || !is_valid_iso_date(&date) {
            return Err(DingtalkError::new("invalid_input", "error_command_failed"));
        }

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::Dws,
                operation: "calendar.list".to_owned(),
                argv: vec![
                    "calendar".to_owned(),
                    "list".to_owned(),
                    "--date".to_owned(),
                    date.clone(),
                    "--format".to_owned(),
                    "json".to_owned(),
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "calendar.list", e))?;

        if res.exit_code != 0 {
            let lowered = res.stderr.to_ascii_lowercase();
            if lowered.contains("auth")
                || lowered.contains("unauthorized")
                || lowered.contains("denied")
            {
                // Terminal auth failure: NO retry, NO write, NO silent re-login.
                self.record_audit(operation_id, "calendar.list", "denied", "auth_denied");
                return Err(DingtalkError::new("auth_denied", "error_auth_denied"));
            }
            self.record_audit(operation_id, "calendar.list", "failed", "command_failed");
            return Err(DingtalkError::new("command_failed", "error_command_failed"));
        }

        let events: Vec<ScheduleEvent> = serde_json::from_str(&res.stdout)
            .map_err(|_| DingtalkError::new("invalid_output", "error_command_failed"))?;
        self.record_audit(operation_id, "calendar.list", "ok", "completed");
        Ok(DingtalkScheduleResult {
            date,
            events,
            mode: res.mode,
        })
    }

    pub fn on_session_closed(&self, session_id: &str) -> usize {
        self.executor.abort_session(session_id)
    }

    pub fn disable(&mut self) -> usize {
        self.enabled = false;
        self.executor.abort_all()
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn delete_data(&mut self) {
        let _ = self.disable();
        self.account = DingtalkAccountState::Unchecked;
        self.signed_in_profile = None;
        self.settings = DingtalkSettings::default();
        self.audit.clear();
    }

    pub fn diagnose(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        match self
            .executor
            .locate(CliToolKind::Dws, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => {}
            CliBinaryStatus::NotInstalled => {
                out.push(("cli_missing".to_owned(), "error_cli_missing".to_owned()));
            }
            CliBinaryStatus::NotExecutable => out.push((
                "cli_not_executable".to_owned(),
                "error_cli_not_executable".to_owned(),
            )),
            CliBinaryStatus::UnsupportedPlatform => {
                out.push(("platform".to_owned(), "error_platform".to_owned()));
            }
            CliBinaryStatus::NoRuntime => {
                out.push(("no_runtime".to_owned(), "error_no_runtime".to_owned()));
            }
        }
        out
    }

    fn ensure_binary(&mut self, operation_id: &str) -> Result<(), DingtalkError> {
        match self
            .executor
            .locate(CliToolKind::Dws, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => Ok(()),
            CliBinaryStatus::NotInstalled => {
                self.account = DingtalkAccountState::NotInstalled;
                self.record_audit(operation_id, "cli.locate", "missing", "error_cli_missing");
                Err(DingtalkError::new("cli_missing", "error_cli_missing"))
            }
            CliBinaryStatus::NotExecutable => Err(DingtalkError::new(
                "cli_not_executable",
                "error_cli_not_executable",
            )),
            CliBinaryStatus::UnsupportedPlatform => {
                Err(DingtalkError::new("platform", "error_platform"))
            }
            CliBinaryStatus::NoRuntime => Err(DingtalkError::new("no_runtime", "error_no_runtime")),
        }
    }

    fn map_exec_err(
        &mut self,
        operation_id: &str,
        action: &str,
        err: CliExecError,
    ) -> DingtalkError {
        let key = match err {
            CliExecError::CliMissing => "error_cli_missing",
            CliExecError::CliNotExecutable => "error_cli_not_executable",
            CliExecError::UnsupportedPlatform => "error_platform",
            CliExecError::NoRuntime | CliExecError::ExecutorUnavailable => "error_no_runtime",
            CliExecError::Revoked | CliExecError::PermissionDenied { .. } => "error_revoked",
            CliExecError::Timeout { .. } => "error_timeout",
            CliExecError::OutputTooLarge { .. } => "error_output_too_large",
            CliExecError::Aborted => "action_cancel",
        };
        self.record_audit(operation_id, action, "failed", key);
        DingtalkError::new(key, key)
    }

    fn record_audit(&mut self, operation_id: &str, action: &str, outcome: &str, detail_code: &str) {
        self.audit.push(AuditRecord {
            operation_id: operation_id.to_owned(),
            package_id: PACKAGE_ID.to_owned(),
            action: action.to_owned(),
            outcome: outcome.to_owned(),
            detail_code: detail_code.to_owned(),
        });
    }
}
