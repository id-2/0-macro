//! Codex `app-server --stdio` wire protocol, environment sanitization, and
//! fixed-fact diagnostics.
//!
//! Diagnostic wording and answer-selection precedence (`final_answer` >
//! `partial_answer` > `phase: null`, never `commentary`) are adapted from
//! `@deepseek-ai/dsh-subagent-codex` (MIT, Copyright (c) 2026 DeepSeek).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

use crate::subagent_codex::PackageError;
use crate::subagent_codex::host::ProviderCliOutcome;

/// Fixed argument vector for the `provider-cli` `codex` adapter.
pub const CODEX_ARGV: &[&str] = &["app-server", "--stdio"];

/// Allowed executable basenames for `provider-cli` `codex`.
pub const ALLOWED_EXECUTABLES: &[&str] = &["codex", "codex.exe"];

/// Non-interactive Codex approval modes (manifest enum values).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionMode {
    Never,
    ApproveForMe,
    BypassApprovalsAndSandbox,
}

impl PermissionMode {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "never" => Ok(Self::Never),
            "approve-for-me" => Ok(Self::ApproveForMe),
            "bypass-approvals-and-sandbox" => Ok(Self::BypassApprovalsAndSandbox),
            _ => Err(PackageError::invalid("unknown permission-mode setting")),
        }
    }

    pub fn approval_policy(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::ApproveForMe => "on-request",
            Self::BypassApprovalsAndSandbox => "never",
        }
    }

    pub fn sandbox_mode(self) -> &'static str {
        match self {
            Self::Never | Self::ApproveForMe => "workspace-write",
            Self::BypassApprovalsAndSandbox => "danger-full-access",
        }
    }
}

/// Validates that the configured executable path targets the allowlisted `codex` CLI.
pub fn validate_executable(executable_path: &str) -> Result<(), PackageError> {
    let trimmed = executable_path.trim();
    if trimmed.is_empty() {
        return Err(PackageError::new(
            "SUBAGENT_EXECUTABLE_MISSING",
            "executable-path must not be empty",
        ));
    }
    let name = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !ALLOWED_EXECUTABLES.contains(&name) {
        return Err(PackageError::new(
            "policy_denied",
            "executable-path must point to the allowlisted codex binary",
        ));
    }
    Ok(())
}

/// Strips credential-shaped variables and all Rox/Macro variables so a
/// delegated Codex child receives ZERO new Rox data access.
pub fn sanitize_env(base: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    const FORBIDDEN_SUBSTRINGS: &[&str] = &[
        "TOKEN",
        "KEY",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "AUTH",
        "COOKIE",
    ];
    const FORBIDDEN_PREFIXES: &[&str] = &["ROX_", "MACRO_", "MCP_"];

    base.iter()
        .filter(|(k, _)| {
            let upper = k.to_ascii_uppercase();
            !FORBIDDEN_SUBSTRINGS.iter().any(|bad| upper.contains(bad))
                && !FORBIDDEN_PREFIXES
                    .iter()
                    .any(|prefix| upper.starts_with(prefix))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Builds the line-delimited JSON-RPC frames for a one-shot ephemeral Codex run:
/// `initialize` -> `initialized` -> `thread/start { cwd, ephemeral: true }` -> `turn/start`.
pub fn build_stdin_frames(
    cwd: &str,
    task: &str,
    mode: PermissionMode,
    model: Option<&str>,
) -> Vec<String> {
    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "clientInfo": { "name": "rox-subagent-codex", "version": "0.1.1" }
        }
    });
    let initialized = json!({
        "jsonrpc": "2.0",
        "method": "initialized",
        "params": {}
    });
    let mut thread_params = json!({
        "cwd": cwd,
        "ephemeral": true,
        "approvalPolicy": mode.approval_policy(),
        "sandbox": mode.sandbox_mode(),
    });
    if let Some(m) = model.filter(|s| !s.trim().is_empty())
        && let Some(obj) = thread_params.as_object_mut()
    {
        obj.insert("model".to_owned(), Value::String(m.trim().to_owned()));
    }
    let thread_start = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "thread/start",
        "params": thread_params
    });
    let turn_start = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "turn/start",
        "params": {
            "input": [{ "type": "text", "text": task }]
        }
    });
    vec![
        init.to_string(),
        initialized.to_string(),
        thread_start.to_string(),
        turn_start.to_string(),
    ]
}

/// Fixed failure stages matching upstream `subagent-codex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureStage {
    Initialize,
    ThreadStart,
    Turn,
    Process,
}

impl FailureStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Initialize => "initialize",
            Self::ThreadStart => "thread-start",
            Self::Turn => "turn",
            Self::Process => "process",
        }
    }
}

/// Fixed failure categories matching upstream `subagent-codex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureCategory {
    Limit,
    AccessPolicy,
    Service,
    Transport,
    ProductError,
    InvalidResult,
    Process,
    Unknown,
}

impl FailureCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::AccessPolicy => "access-policy",
            Self::Service => "service",
            Self::Transport => "transport",
            Self::ProductError => "product-error",
            Self::InvalidResult => "invalid-result",
            Self::Process => "process",
            Self::Unknown => "unknown",
        }
    }
}

/// Formats fixed-fact failure diagnostic (never embeds raw stderr or secrets).
pub fn failure_diagnostic(
    stage: FailureStage,
    category: FailureCategory,
    http_status: Option<u16>,
    exit_code: Option<i32>,
    signal: Option<&str>,
) -> String {
    let mut fields = vec![
        "product: Codex".to_owned(),
        format!("stage: {}", stage.as_str()),
        format!("category: {}", category.as_str()),
    ];
    if let Some(status) = http_status {
        fields.push(format!("HTTP status: {status}"));
    }
    if let Some(code) = exit_code {
        fields.push(format!("exit code: {code}"));
    }
    if let Some(sig) = signal {
        fields.push(format!("signal: {sig}"));
    }
    format!("Product subagent failure ({})", fields.join("; "))
}

/// Parsed outcome of one Codex `app-server --stdio` turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireResult {
    Completed { thread_id: String, answer: String },
    Aborted,
    NotSignedIn { diagnostic: String },
    Failed { diagnostic: String },
}

fn classify_error_code(err: &Value) -> (FailureCategory, bool) {
    let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
    let data_cat = err
        .get("data")
        .and_then(|d| d.get("category"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if code == 401 || data_cat == "auth" || data_cat == "unauthenticated" {
        return (FailureCategory::AccessPolicy, true);
    }
    match data_cat {
        "limit" | "rate_limit" => (FailureCategory::Limit, false),
        "access-policy" => (FailureCategory::AccessPolicy, false),
        "service" => (FailureCategory::Service, false),
        "transport" => (FailureCategory::Transport, false),
        "product-error" => (FailureCategory::ProductError, false),
        _ => (FailureCategory::Unknown, false),
    }
}

/// Parses stdout JSON-RPC frames from `codex app-server --stdio` according to
/// the upstream precedence rules:
/// `final_answer` > `partial_answer` > `phase: null`; `commentary` is ignored.
pub fn parse_outcome(outcome: &ProviderCliOutcome) -> WireResult {
    if outcome.cancelled {
        return WireResult::Aborted;
    }

    let mut init_ok = false;
    let mut thread_id: Option<String> = None;
    let mut turn_completed = false;
    let mut final_answer: Option<String> = None;
    let mut partial_answer: Option<String> = None;
    let mut unphased_answer: Option<String> = None;

    for raw in &outcome.stdout_frames {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<Value>(trimmed) else {
            return WireResult::Failed {
                diagnostic: failure_diagnostic(
                    if !init_ok {
                        FailureStage::Initialize
                    } else if thread_id.is_none() {
                        FailureStage::ThreadStart
                    } else {
                        FailureStage::Turn
                    },
                    FailureCategory::Transport,
                    outcome.http_status,
                    outcome.exit_code,
                    outcome.signal.as_deref(),
                ),
            };
        };

        // JSON-RPC error response
        if let Some(err) = frame.get("error") {
            let stage = match frame.get("id").and_then(Value::as_i64) {
                Some(1) => FailureStage::Initialize,
                Some(2) => FailureStage::ThreadStart,
                _ => FailureStage::Turn,
            };
            let (category, is_auth) = classify_error_code(err);
            let diagnostic = failure_diagnostic(
                stage,
                category,
                outcome.http_status,
                outcome.exit_code,
                outcome.signal.as_deref(),
            );
            return if is_auth {
                WireResult::NotSignedIn { diagnostic }
            } else {
                WireResult::Failed { diagnostic }
            };
        }

        // JSON-RPC success responses for initialize (id 1) and thread/start (id 2)
        if let Some(id) = frame.get("id").and_then(Value::as_i64) {
            if id == 1 && frame.get("result").is_some() {
                init_ok = true;
            } else if id == 2
                && let Some(tid) = frame
                    .get("result")
                    .and_then(|r| r.get("threadId"))
                    .and_then(Value::as_str)
            {
                thread_id = Some(tid.to_owned());
            }
            continue;
        }

        // Notifications
        let method = frame.get("method").and_then(Value::as_str).unwrap_or("");
        match method {
            "item/agentMessage" => {
                let params = frame.get("params").unwrap_or(&Value::Null);
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if text.is_empty() {
                    continue;
                }
                match params.get("phase").and_then(Value::as_str) {
                    Some("final_answer") => final_answer = Some(text.to_owned()),
                    Some("partial_answer") => partial_answer = Some(text.to_owned()),
                    Some("commentary") => {} // NEVER enters parent session
                    None => unphased_answer = Some(text.to_owned()),
                    Some(_) => {}
                }
            }
            "turn/completed" => {
                turn_completed = true;
            }
            _ => {}
        }
    }

    if !init_ok {
        return WireResult::Failed {
            diagnostic: failure_diagnostic(
                FailureStage::Initialize,
                FailureCategory::Unknown,
                outcome.http_status,
                outcome.exit_code,
                outcome.signal.as_deref(),
            ),
        };
    }

    let Some(tid) = thread_id else {
        return WireResult::Failed {
            diagnostic: failure_diagnostic(
                FailureStage::ThreadStart,
                FailureCategory::Unknown,
                outcome.http_status,
                outcome.exit_code,
                outcome.signal.as_deref(),
            ),
        };
    };

    if !turn_completed {
        return WireResult::Failed {
            diagnostic: failure_diagnostic(
                FailureStage::Turn,
                FailureCategory::Process,
                outcome.http_status,
                outcome.exit_code,
                outcome.signal.as_deref(),
            ),
        };
    }

    let chosen = final_answer.or(partial_answer).or(unphased_answer);
    match chosen {
        Some(answer) => WireResult::Completed {
            thread_id: tid,
            answer,
        },
        None => WireResult::Failed {
            diagnostic: failure_diagnostic(
                FailureStage::Turn,
                FailureCategory::InvalidResult,
                outcome.http_status,
                outcome.exit_code,
                outcome.signal.as_deref(),
            ),
        },
    }
}
