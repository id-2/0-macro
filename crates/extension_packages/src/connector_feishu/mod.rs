//! Server module for D26 `rox.connector.feishu` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-feishu` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Runs strictly allow-listed `lark-cli` commands through `provider-cli`
//! (`CliExecutor`). NEVER auto-installs `lark-cli`: when missing, returns clear
//! diagnostics (`NotInstalled`, `error_cli_missing`) with zero process launches,
//! zero network calls, and zero files written.

pub mod previous;
#[cfg(test)]
mod test;

use crate::provider_cli::{
    AuditRecord, CliBinaryStatus, CliExecError, CliExecutor, CliRunRequest, CliToolKind,
    DEFAULT_TIMEOUT_MS, ExecutionMode, INTERACTIVE_TIMEOUT_MS, is_allowed_auth_url, is_safe_arg,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.connector.feishu";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const ALLOWED_AUTH_HOSTS: &[&str] = &["feishu.cn", "larksuite.com"];
pub const SERVER_HANDLERS: &[&str] = &["toolRun", "cliAdapter", "onSessionClosed"];

const SIGNED_OUT_STATUSES: &[&str] = &["missing", "not_configured", "needs_refresh"];

/// Account state parsed from `lark-cli auth status --verify --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum FeishuAccountState {
    Unchecked,
    NotInstalled,
    Unconfigured,
    SignedOut {
        app_id: String,
    },
    Unverified {
        app_id: String,
    },
    Connected {
        app_id: String,
        user_name: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeishuSettings {
    pub bin_dir: Option<String>,
    pub allow_changes: bool,
    pub command_timeout_ms: u32,
}

impl Default for FeishuSettings {
    fn default() -> Self {
        Self {
            bin_dir: None,
            allow_changes: false,
            command_timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

/// Typed tool input for `ext__rox_connector_feishu__run`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FeishuAction {
    #[serde(rename = "doc.read")]
    DocRead { target: String },
    #[serde(rename = "doc.search")]
    DocSearch { query: String },
    #[serde(rename = "doc.write")]
    DocWrite { target: String, content: String },
}

/// Normalized document view returned to the conversation card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeishuDocumentResult {
    pub target: String,
    pub title: String,
    pub content: String,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeishuError {
    pub code: String,
    pub message_key: String,
}

impl FeishuError {
    fn new(code: impl Into<String>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_key: message_key.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct NotConfiguredErr {
    ok: bool,
    error: NotConfiguredInner,
}

#[derive(Debug, Deserialize)]
struct NotConfiguredInner {
    subtype: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStatus {
    app_id: String,
    identities: RawIdentities,
}

#[derive(Debug, Deserialize)]
struct RawIdentities {
    user: RawUser,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawUser {
    status: String,
    available: bool,
    verified: Option<bool>,
    user_name: Option<String>,
    open_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawDocPayload {
    title: String,
    content: String,
}

/// Pure status parser ported from upstream `feishu/src/account.ts`.
pub fn parse_auth_status(
    exit_code: i32,
    stdout: &str,
    stderr: &str,
) -> Result<(FeishuAccountState, Option<String>), FeishuError> {
    if exit_code != 0 {
        if let Ok(err) = serde_json::from_str::<NotConfiguredErr>(stderr)
            && !err.ok
            && err.error.subtype == "not_configured"
        {
            return Ok((FeishuAccountState::Unconfigured, None));
        }
        return Err(FeishuError::new("command_failed", "error_command_failed"));
    }
    let parsed: RawStatus = serde_json::from_str(stdout)
        .map_err(|_| FeishuError::new("invalid_status", "error_unverified"))?;
    if parsed.app_id.is_empty() {
        return Err(FeishuError::new("invalid_status", "error_unverified"));
    }
    let user = parsed.identities.user;
    let state = if user.available && user.verified == Some(true) {
        FeishuAccountState::Connected {
            app_id: parsed.app_id,
            user_name: user.user_name,
        }
    } else if SIGNED_OUT_STATUSES.contains(&user.status.as_str()) {
        FeishuAccountState::SignedOut {
            app_id: parsed.app_id,
        }
    } else {
        FeishuAccountState::Unverified {
            app_id: parsed.app_id,
        }
    };
    Ok((state, user.open_id))
}

/// Validates an authorization URL emitted by `lark-cli config init` / `auth login`.
pub fn validate_feishu_auth_url(url: &str) -> bool {
    is_allowed_auth_url(url, ALLOWED_AUTH_HOSTS)
}

/// Host service for D26 `rox.connector.feishu`.
pub struct FeishuConnectorService {
    executor: Arc<dyn CliExecutor>,
    settings: FeishuSettings,
    enabled: bool,
    account: FeishuAccountState,
    audit: Vec<AuditRecord>,
}

impl FeishuConnectorService {
    pub fn new(executor: Arc<dyn CliExecutor>, settings: FeishuSettings) -> Self {
        Self {
            executor,
            settings,
            enabled: true,
            account: FeishuAccountState::Unchecked,
            audit: Vec::new(),
        }
    }

    pub fn account(&self) -> &FeishuAccountState {
        &self.account
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    /// Checks binary presence without auto-installing, then runs `lark-cli auth status --verify --json`.
    pub fn check_account(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<FeishuAccountState, FeishuError> {
        if !self.enabled {
            return Err(FeishuError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary_or_diagnose(operation_id)?;

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::LarkCli,
                operation: "auth-status".to_owned(),
                argv: vec![
                    "auth".to_owned(),
                    "status".to_owned(),
                    "--verify".to_owned(),
                    "--json".to_owned(),
                ],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-status", e))?;

        let (state, _open_id) = parse_auth_status(res.exit_code, &res.stdout, &res.stderr)?;
        self.account = state.clone();
        self.record_audit(operation_id, "auth.check", "ok", "verified");
        Ok(state)
    }

    /// Signs out through `lark-cli auth logout --json`.
    pub fn sign_out(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<FeishuAccountState, FeishuError> {
        if !self.enabled {
            return Err(FeishuError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary_or_diagnose(operation_id)?;
        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::LarkCli,
                operation: "auth-logout".to_owned(),
                argv: vec!["auth".to_owned(), "logout".to_owned(), "--json".to_owned()],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id: session_id.clone(),
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-logout", e))?;
        if res.exit_code != 0 {
            return Err(FeishuError::new("command_failed", "error_command_failed"));
        }
        self.check_account(operation_id, session_id)
    }

    /// Executes one allow-listed typed action for `ext__rox_connector_feishu__run`.
    pub fn run_action(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
        action: FeishuAction,
    ) -> Result<FeishuDocumentResult, FeishuError> {
        if !self.enabled {
            return Err(FeishuError::new("deactivated", "error_revoked"));
        }
        // Check write permission gate before touching CLI.
        if matches!(action, FeishuAction::DocWrite { .. }) && !self.settings.allow_changes {
            self.record_audit(operation_id, "doc.write", "denied", "change_not_allowed");
            return Err(FeishuError::new(
                "change_not_allowed",
                "error_change_not_allowed",
            ));
        }

        // Locate binary first — if missing, zero process launches and zero auto-install!
        self.ensure_binary_or_diagnose(operation_id)?;

        // Confirm account is connected.
        let status = self.check_account(operation_id, session_id.clone())?;
        if !matches!(status, FeishuAccountState::Connected { .. }) {
            let key = match status {
                FeishuAccountState::Unconfigured => "error_no_app",
                FeishuAccountState::Unverified { .. } => "error_unverified",
                _ => "error_signed_out",
            };
            self.record_audit(operation_id, "run", "denied", key);
            return Err(FeishuError::new("not_connected", key));
        }

        let (op_name, argv, target_label) = match action {
            FeishuAction::DocRead { target } => {
                if !is_safe_arg(&target, 128) {
                    return Err(FeishuError::new("invalid_input", "error_command_failed"));
                }
                (
                    "doc.read",
                    vec![
                        "doc".to_owned(),
                        "read".to_owned(),
                        "--token".to_owned(),
                        target.clone(),
                        "--json".to_owned(),
                    ],
                    target,
                )
            }
            FeishuAction::DocSearch { query } => {
                if !is_safe_arg(&query, 256) {
                    return Err(FeishuError::new("invalid_input", "error_command_failed"));
                }
                (
                    "doc.search",
                    vec![
                        "doc".to_owned(),
                        "search".to_owned(),
                        "--query".to_owned(),
                        query.clone(),
                        "--json".to_owned(),
                    ],
                    query,
                )
            }
            FeishuAction::DocWrite { target, content } => {
                if !is_safe_arg(&target, 128) || content.len() > 65_536 {
                    return Err(FeishuError::new("invalid_input", "error_command_failed"));
                }
                (
                    "doc.write",
                    vec![
                        "doc".to_owned(),
                        "update".to_owned(),
                        "--token".to_owned(),
                        target.clone(),
                        "--content".to_owned(),
                        content,
                        "--json".to_owned(),
                    ],
                    target,
                )
            }
        };

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::LarkCli,
                operation: op_name.to_owned(),
                argv,
                timeout_ms: self.settings.command_timeout_ms.min(INTERACTIVE_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, op_name, e))?;

        if res.exit_code != 0 {
            self.record_audit(operation_id, op_name, "failed", "command_failed");
            return Err(FeishuError::new("command_failed", "error_command_failed"));
        }

        let parsed: RawDocPayload = serde_json::from_str(&res.stdout)
            .map_err(|_| FeishuError::new("invalid_output", "error_command_failed"))?;
        self.record_audit(operation_id, op_name, "ok", "completed");
        Ok(FeishuDocumentResult {
            target: target_label,
            title: parsed.title,
            content: parsed.content,
            mode: res.mode,
        })
    }

    pub fn on_session_closed(&self, session_id: &str) -> usize {
        self.executor.abort_session(session_id)
    }

    /// Disables the package, aborts any running CLI process, and leaves vendor CLI config untouched.
    pub fn disable(&mut self) -> usize {
        self.enabled = false;
        self.executor.abort_all()
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Clears host-side cached account state and audit log without modifying user's CLI config.
    pub fn delete_data(&mut self) {
        let _ = self.disable();
        self.account = FeishuAccountState::Unchecked;
        self.settings = FeishuSettings::default();
        self.audit.clear();
    }

    pub fn diagnose(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        match self
            .executor
            .locate(CliToolKind::LarkCli, self.settings.bin_dir.as_deref())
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

    fn ensure_binary_or_diagnose(&mut self, operation_id: &str) -> Result<(), FeishuError> {
        match self
            .executor
            .locate(CliToolKind::LarkCli, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => Ok(()),
            CliBinaryStatus::NotInstalled => {
                self.account = FeishuAccountState::NotInstalled;
                self.record_audit(operation_id, "cli.locate", "missing", "error_cli_missing");
                Err(FeishuError::new("cli_missing", "error_cli_missing"))
            }
            CliBinaryStatus::NotExecutable => {
                self.account = FeishuAccountState::NotInstalled;
                Err(FeishuError::new(
                    "cli_not_executable",
                    "error_cli_not_executable",
                ))
            }
            CliBinaryStatus::UnsupportedPlatform => {
                Err(FeishuError::new("platform", "error_platform"))
            }
            CliBinaryStatus::NoRuntime => Err(FeishuError::new("no_runtime", "error_no_runtime")),
        }
    }

    fn map_exec_err(&mut self, operation_id: &str, action: &str, err: CliExecError) -> FeishuError {
        let key = match err {
            CliExecError::CliMissing => {
                self.account = FeishuAccountState::NotInstalled;
                "error_cli_missing"
            }
            CliExecError::CliNotExecutable => "error_cli_not_executable",
            CliExecError::UnsupportedPlatform => "error_platform",
            CliExecError::NoRuntime => "error_no_runtime",
            CliExecError::Revoked | CliExecError::PermissionDenied { .. } => "error_revoked",
            CliExecError::Timeout { .. } => "error_timeout",
            CliExecError::OutputTooLarge { .. } => "error_output_too_large",
            CliExecError::Aborted => "action_cancel",
            CliExecError::ExecutorUnavailable => "error_no_runtime",
        };
        self.record_audit(operation_id, action, "failed", key);
        FeishuError::new(key, key)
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
