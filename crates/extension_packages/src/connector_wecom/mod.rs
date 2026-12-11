//! Server module for D27 `rox.connector.wecom` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-wecom` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Searches the corporate directory via `wecom-cli` (`provider-cli`), strips internal
//! vendor IDs from returned contacts, and adds a durable host-side revocation mark on
//! disconnect because `wecom-cli` lacks a revoke command: after disconnect, data and
//! commands become unavailable immediately with zero CLI launches.

pub mod previous;
#[cfg(test)]
mod test;

use crate::provider_cli::{
    AuditRecord, CliBinaryStatus, CliExecError, CliExecutor, CliRunRequest, CliToolKind,
    DEFAULT_TIMEOUT_MS, ExecutionMode, is_allowed_auth_url, is_safe_arg,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.connector.wecom";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const ALLOWED_AUTH_HOSTS: &[&str] = &["work.weixin.qq.com"];
pub const SERVER_HANDLERS: &[&str] = &["toolRun", "cliAdapter", "onSessionClosed"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum WecomAccountState {
    Unchecked,
    NotInstalled,
    Unauthorized,
    Authorized { bot_id: Option<String> },
    RevokedByHost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WecomSettings {
    pub bin_dir: Option<String>,
    pub allow_changes: bool,
    pub command_timeout_ms: u32,
}

impl Default for WecomSettings {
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
pub enum WecomAction {
    #[serde(rename = "contact.search")]
    ContactSearch { query: String },
}

/// Public contact card: internal vendor IDs (`userid`, `open_userid`, `bot_id`, `corp_id`)
/// are stripped before reaching the card or model context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicContact {
    pub name: String,
    pub department: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WecomSearchResult {
    pub query: String,
    pub contacts: Vec<PublicContact>,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WecomError {
    pub code: String,
    pub message_key: String,
}

impl WecomError {
    fn new(code: impl Into<String>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_key: message_key.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawContact {
    name: String,
    #[serde(default)]
    department: String,
    #[serde(default)]
    title: String,
    // Intentionally ignored when constructing `PublicContact`:
    #[serde(default)]
    #[allow(dead_code)]
    userid: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    open_userid: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    bot_id: Option<String>,
}

/// Parses plain-text output of `wecom-cli auth show` (ported from upstream `wecom/src/account.ts`).
pub fn parse_auth_show(exit_code: i32, stdout: &str) -> Result<WecomAccountState, WecomError> {
    if exit_code != 0 {
        return Err(WecomError::new("command_failed", "error_command_failed"));
    }
    let mut status: Option<&str> = None;
    let mut bot_id: Option<String> = None;
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if let Some(rest) = line.strip_prefix("Status:") {
            let val = rest.trim();
            if val == "authorized" || val == "unauthorized" {
                status = Some(val);
            }
        } else if let Some(rest) = line.strip_prefix("Bot ID:") {
            let val = rest.trim();
            if !val.is_empty() && !val.contains(char::is_whitespace) {
                bot_id = Some(val.to_owned());
            }
        }
    }
    match status {
        Some("authorized") => Ok(WecomAccountState::Authorized { bot_id }),
        Some("unauthorized") => Ok(WecomAccountState::Unauthorized),
        _ => Err(WecomError::new("unknown_status", "error_unverified")),
    }
}

pub fn validate_wecom_auth_url(url: &str) -> bool {
    is_allowed_auth_url(url, ALLOWED_AUTH_HOSTS)
}

/// Host service for D27 `rox.connector.wecom`.
pub struct WecomConnectorService {
    executor: Arc<dyn CliExecutor>,
    settings: WecomSettings,
    enabled: bool,
    /// Host-side revocation mark set on disconnect; blocks ALL commands and checks
    /// immediately until an explicit new `connect` completes.
    revocation_mark: bool,
    account: WecomAccountState,
    cached_contacts: Vec<PublicContact>,
    audit: Vec<AuditRecord>,
}

impl WecomConnectorService {
    pub fn new(executor: Arc<dyn CliExecutor>, settings: WecomSettings) -> Self {
        Self {
            executor,
            settings,
            enabled: true,
            revocation_mark: false,
            account: WecomAccountState::Unchecked,
            cached_contacts: Vec::new(),
            audit: Vec::new(),
        }
    }

    pub fn account(&self) -> &WecomAccountState {
        &self.account
    }

    pub fn is_revoked(&self) -> bool {
        self.revocation_mark
    }

    pub fn cached_contacts(&self) -> &[PublicContact] {
        &self.cached_contacts
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    /// True only while enabled and not disconnected on the host.
    pub fn is_tool_available(&self) -> bool {
        self.enabled && !self.revocation_mark
    }

    /// Disconnects the WeCom account on the Rox host:
    /// - sets durable `revocation_mark = true`
    /// - clears cached account view and contact data immediately
    /// - aborts any in-flight CLI process
    ///
    /// Subsequent commands and checks are refused with `error_revoked` (0 CLI launches).
    pub fn disconnect(&mut self, operation_id: &str) -> usize {
        self.revocation_mark = true;
        self.account = WecomAccountState::RevokedByHost;
        self.cached_contacts.clear();
        let aborted = self.executor.abort_all();
        self.record_audit(
            operation_id,
            "account.disconnect",
            "revoked",
            "error_revoked",
        );
        aborted
    }

    /// Re-connects through `wecom-cli auth init --noninteractive --no-browser` and clears revocation mark on success.
    pub fn reconnect(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<WecomAccountState, WecomError> {
        if !self.enabled {
            return Err(WecomError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;
        let init = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::WecomCli,
                operation: "auth-init".to_owned(),
                argv: vec![
                    "auth".to_owned(),
                    "init".to_owned(),
                    "--noninteractive".to_owned(),
                    "--no-browser".to_owned(),
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: true,
                session_id: session_id.clone(),
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-init", e))?;
        if init.exit_code != 0 {
            return Err(WecomError::new("command_failed", "error_command_failed"));
        }
        self.revocation_mark = false;
        self.check_account(operation_id, session_id)
    }

    pub fn check_account(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<WecomAccountState, WecomError> {
        if !self.enabled {
            return Err(WecomError::new("deactivated", "error_revoked"));
        }
        if self.revocation_mark {
            self.record_audit(operation_id, "auth.check", "denied", "error_revoked");
            return Err(WecomError::new("revoked", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::WecomCli,
                operation: "auth-status".to_owned(),
                argv: vec!["auth".to_owned(), "show".to_owned()],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-status", e))?;

        let state = parse_auth_show(res.exit_code, &res.stdout)?;
        self.account = state.clone();
        self.record_audit(operation_id, "auth.check", "ok", "checked");
        Ok(state)
    }

    pub fn run_action(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
        action: WecomAction,
    ) -> Result<WecomSearchResult, WecomError> {
        if !self.enabled {
            return Err(WecomError::new("deactivated", "error_revoked"));
        }
        if self.revocation_mark {
            self.record_audit(operation_id, "contact.search", "denied", "error_revoked");
            return Err(WecomError::new("revoked", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;

        let status = self.check_account(operation_id, session_id.clone())?;
        if !matches!(status, WecomAccountState::Authorized { .. }) {
            self.record_audit(operation_id, "contact.search", "denied", "error_signed_out");
            return Err(WecomError::new("signed_out", "error_signed_out"));
        }

        let WecomAction::ContactSearch { query } = action;
        if !is_safe_arg(&query, 128) {
            return Err(WecomError::new("invalid_input", "error_command_failed"));
        }

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::WecomCli,
                operation: "contact.search".to_owned(),
                argv: vec![
                    "contact".to_owned(),
                    "search".to_owned(),
                    "--query".to_owned(),
                    query.clone(),
                    "--json".to_owned(),
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "contact.search", e))?;

        if res.exit_code != 0 {
            return Err(WecomError::new("command_failed", "error_command_failed"));
        }

        let raw: Vec<RawContact> = serde_json::from_str(&res.stdout)
            .map_err(|_| WecomError::new("invalid_output", "error_command_failed"))?;
        let contacts: Vec<PublicContact> = raw
            .into_iter()
            .map(|c| PublicContact {
                name: c.name,
                department: c.department,
                title: c.title,
            })
            .collect();
        self.cached_contacts = contacts.clone();
        self.record_audit(operation_id, "contact.search", "ok", "completed");
        Ok(WecomSearchResult {
            query,
            contacts,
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
        self.account = WecomAccountState::Unchecked;
        self.cached_contacts.clear();
        self.settings = WecomSettings::default();
        self.audit.clear();
    }

    pub fn diagnose(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if self.revocation_mark {
            out.push(("revoked".to_owned(), "error_revoked".to_owned()));
        }
        match self
            .executor
            .locate(CliToolKind::WecomCli, self.settings.bin_dir.as_deref())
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

    fn ensure_binary(&mut self, operation_id: &str) -> Result<(), WecomError> {
        match self
            .executor
            .locate(CliToolKind::WecomCli, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => Ok(()),
            CliBinaryStatus::NotInstalled => {
                self.account = WecomAccountState::NotInstalled;
                self.record_audit(operation_id, "cli.locate", "missing", "error_cli_missing");
                Err(WecomError::new("cli_missing", "error_cli_missing"))
            }
            CliBinaryStatus::NotExecutable => Err(WecomError::new(
                "cli_not_executable",
                "error_cli_not_executable",
            )),
            CliBinaryStatus::UnsupportedPlatform => {
                Err(WecomError::new("platform", "error_platform"))
            }
            CliBinaryStatus::NoRuntime => Err(WecomError::new("no_runtime", "error_no_runtime")),
        }
    }

    fn map_exec_err(&mut self, operation_id: &str, action: &str, err: CliExecError) -> WecomError {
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
        WecomError::new(key, key)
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
