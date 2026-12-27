//! Headless Agent SDK `stream-json` protocol, environment isolation, and
//! fixed-fact diagnostics for `rox.subagent-claude-code`.
//!
//! Adapted from `@deepseek-ai/dsh-subagent-claude-code` (MIT, Copyright (c)
//! 2026 DeepSeek).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

use crate::subagent_claude_code::PackageError;
use crate::subagent_claude_code::host::{
    ProviderCliOutcome, ProviderStreamEvent, ProviderStreamKind,
};

pub const ALLOWED_EXECUTABLES: &[&str] = &["claude", "claude.exe"];
pub const MAX_STREAM_EVENTS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionMode {
    DontAsk,
    AcceptEdits,
    Auto,
    Plan,
    BypassPermissions,
}

impl PermissionMode {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "dont-ask" => Ok(Self::DontAsk),
            "accept-edits" => Ok(Self::AcceptEdits),
            "auto" => Ok(Self::Auto),
            "plan" => Ok(Self::Plan),
            "bypass-permissions" => Ok(Self::BypassPermissions),
            _ => Err(PackageError::invalid("unknown permission-mode setting")),
        }
    }

    /// Maps kebab-case manifest enum value to the Claude Code CLI / Agent SDK flag.
    pub fn cli_value(self) -> &'static str {
        match self {
            Self::DontAsk => "dontAsk",
            Self::AcceptEdits => "acceptEdits",
            Self::Auto => "auto",
            Self::Plan => "plan",
            Self::BypassPermissions => "bypassPermissions",
        }
    }
}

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
            "executable-path must point to the allowlisted claude binary",
        ));
    }
    Ok(())
}

/// Strips secret-shaped variables and all Rox/Macro/MCP variables so the
/// delegated Claude Code child receives ZERO new Rox data access.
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

/// Builds deterministic headless argv with `--no-session-persistence` (no shared
/// history between delegations) and `--disallowedTools AskUserQuestion`.
pub fn build_argv(mode: PermissionMode, model: Option<&str>) -> Vec<String> {
    let mut argv = vec![
        "--print".to_owned(),
        "--output-format".to_owned(),
        "stream-json".to_owned(),
        "--verbose".to_owned(),
        "--no-session-persistence".to_owned(),
        "--disallowedTools".to_owned(),
        "AskUserQuestion".to_owned(),
        "--permission-mode".to_owned(),
        mode.cli_value().to_owned(),
    ];
    if let Some(m) = model.filter(|s| !s.trim().is_empty()) {
        argv.push("--model".to_owned());
        argv.push(m.trim().to_owned());
    }
    argv
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureStage {
    QueryStart,
    QueryRun,
    Process,
}

impl FailureStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::QueryStart => "query-start",
            Self::QueryRun => "query-run",
            Self::Process => "process",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureCategory {
    Limit,
    ProductError,
    InvalidResult,
    Process,
    Unknown,
}

impl FailureCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::ProductError => "product-error",
            Self::InvalidResult => "invalid-result",
            Self::Process => "process",
            Self::Unknown => "unknown",
        }
    }
}

pub fn failure_diagnostic(
    stage: FailureStage,
    category: FailureCategory,
    exit_code: Option<i32>,
    signal: Option<&str>,
) -> String {
    let mut fields = vec![
        "product: Claude Code".to_owned(),
        format!("stage: {}", stage.as_str()),
        format!("category: {}", category.as_str()),
    ];
    if let Some(code) = exit_code {
        fields.push(format!("exit code: {code}"));
    }
    if let Some(sig) = signal {
        fields.push(format!("signal: {sig}"));
    }
    format!("Product subagent failure ({})", fields.join("; "))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamResult {
    Completed { answer: String },
    Aborted,
    NotSignedIn { diagnostic: String },
    Failed { diagnostic: String },
}

fn sdk_failure_category(subtype: &str) -> FailureCategory {
    match subtype {
        "error_max_turns" | "error_max_budget_usd" | "error_max_structured_output_retries" => {
            FailureCategory::Limit
        }
        "error_during_execution" => FailureCategory::ProductError,
        _ => FailureCategory::Unknown,
    }
}

fn looks_like_auth_failure(frame: &Value) -> bool {
    let subtype = frame.get("subtype").and_then(Value::as_str).unwrap_or("");
    let err_code = frame.get("errorCode").and_then(Value::as_str).unwrap_or("");
    subtype == "error_authentication"
        || subtype == "authentication_failed"
        || err_code == "authentication_failed"
        || err_code == "not_signed_in"
}

/// Parses Agent SDK `stream-json` lines. Accepts ONLY a `result` event with
/// `subtype == "success"`, `is_error == false`, and non-blank `result` text.
/// Raw product error text and child stderr NEVER leak into the return value.
pub fn parse_stream(outcome: &ProviderCliOutcome) -> StreamResult {
    if outcome.cancelled {
        return StreamResult::Aborted;
    }
    if outcome.auth_failed {
        return StreamResult::NotSignedIn {
            diagnostic: "Claude Code is not signed in on this machine. Sign in, then retry."
                .to_owned(),
        };
    }

    let mut saw_init = false;
    let mut final_result: Option<StreamResult> = None;

    for line in &outcome.stdout_lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if looks_like_auth_failure(&frame) {
            return StreamResult::NotSignedIn {
                diagnostic: "Claude Code is not signed in on this machine. Sign in, then retry."
                    .to_owned(),
            };
        }
        let kind = frame.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "system" && frame.get("subtype").and_then(Value::as_str) == Some("init") {
            saw_init = true;
            continue;
        }
        if kind == "result" {
            let subtype = frame.get("subtype").and_then(Value::as_str).unwrap_or("");
            let is_error = frame
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if subtype == "success" && !is_error {
                let text = frame
                    .get("result")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                if text.is_empty() {
                    final_result = Some(StreamResult::Failed {
                        diagnostic: failure_diagnostic(
                            FailureStage::QueryRun,
                            FailureCategory::InvalidResult,
                            outcome.exit_code,
                            outcome.signal.as_deref(),
                        ),
                    });
                } else {
                    final_result = Some(StreamResult::Completed {
                        answer: text.to_owned(),
                    });
                }
            } else {
                final_result = Some(StreamResult::Failed {
                    diagnostic: failure_diagnostic(
                        if saw_init {
                            FailureStage::QueryRun
                        } else {
                            FailureStage::QueryStart
                        },
                        sdk_failure_category(subtype),
                        outcome.exit_code,
                        outcome.signal.as_deref(),
                    ),
                });
            }
        }
    }

    if let Some(res) = final_result {
        return res;
    }

    let stage = if saw_init {
        FailureStage::QueryRun
    } else {
        FailureStage::QueryStart
    };
    let category = if outcome.exit_code.unwrap_or(0) != 0 || outcome.signal.is_some() {
        FailureCategory::Process
    } else {
        FailureCategory::InvalidResult
    };
    StreamResult::Failed {
        diagnostic: failure_diagnostic(
            stage,
            category,
            outcome.exit_code,
            outcome.signal.as_deref(),
        ),
    }
}

/// Projects `stream-json` lines into bounded, stderr-free stream events for live UI logs.
/// Raw auth details and child stderr never enter the returned events.
pub fn parse_stream_events(outcome: &ProviderCliOutcome, base_ms: u64) -> Vec<ProviderStreamEvent> {
    let mut events = Vec::new();
    let mut seq = 0u64;

    if outcome.cancelled {
        events.push(ProviderStreamEvent {
            seq: 1,
            kind: ProviderStreamKind::Status,
            text: "Delegated Claude Code run cancelled.".to_owned(),
            phase: None,
            at_ms: base_ms,
        });
        return events;
    }

    if outcome.auth_failed {
        events.push(ProviderStreamEvent {
            seq: 1,
            kind: ProviderStreamKind::Status,
            text: "Authentication required for Claude Code CLI.".to_owned(),
            phase: None,
            at_ms: base_ms,
        });
        return events;
    }

    for line in &outcome.stdout_lines {
        if events.len() >= MAX_STREAM_EVENTS {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(frame) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if looks_like_auth_failure(&frame) {
            seq += 1;
            events.push(ProviderStreamEvent {
                seq,
                kind: ProviderStreamKind::Status,
                text: "Authentication required for Claude Code CLI.".to_owned(),
                phase: None,
                at_ms: base_ms,
            });
            break;
        }
        let kind = frame.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "system" => {
                let subtype = frame.get("subtype").and_then(Value::as_str).unwrap_or("");
                if subtype == "init" {
                    seq += 1;
                    events.push(ProviderStreamEvent {
                        seq,
                        kind: ProviderStreamKind::Init,
                        text: "Claude Code session initialized.".to_owned(),
                        phase: Some("init".to_owned()),
                        at_ms: base_ms,
                    });
                }
            }
            "assistant" => {
                if let Some(msg) = frame.get("message").and_then(Value::as_str) {
                    let clean = msg.trim();
                    if !clean.is_empty() {
                        seq += 1;
                        events.push(ProviderStreamEvent {
                            seq,
                            kind: ProviderStreamKind::Message,
                            text: clean.chars().take(1_000).collect(),
                            phase: None,
                            at_ms: base_ms,
                        });
                    }
                }
            }
            "result" => {
                let subtype = frame.get("subtype").and_then(Value::as_str).unwrap_or("");
                let is_error = frame
                    .get("is_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                seq += 1;
                if subtype == "success" && !is_error {
                    let text = frame
                        .get("result")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("completed");
                    events.push(ProviderStreamEvent {
                        seq,
                        kind: ProviderStreamKind::Result,
                        text: text.chars().take(1_000).collect(),
                        phase: Some("result".to_owned()),
                        at_ms: base_ms,
                    });
                } else {
                    events.push(ProviderStreamEvent {
                        seq,
                        kind: ProviderStreamKind::Status,
                        text: format!("Run ended with status: {subtype}"),
                        phase: Some("error".to_owned()),
                        at_ms: base_ms,
                    });
                }
            }
            _ => {}
        }
    }

    events
}
