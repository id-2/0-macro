use crate::provider_cli::{ExecutionMode, MAX_STDERR_BYTES, MAX_STDOUT_BYTES, is_safe_arg};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.provider-pi";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = "pi-acp";
pub const HANDLERS: &[&str] = &["adapterPi", "toolRun"];
pub const MAX_PROMPT_CHARS: usize = 32_768;
pub const ALLOWED_EXECUTABLES: &[&str] = &["pi", "pi.exe"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageError {
    pub code: String,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }

    pub fn invalid(detail: impl Into<String>) -> Self {
        Self::new("invalid_input", detail)
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompactionStrategy {
    Auto,
    Manual,
    PreserveRecent,
}

impl CompactionStrategy {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw.trim() {
            "auto" => Ok(Self::Auto),
            "manual" => Ok(Self::Manual),
            "preserve-recent" => Ok(Self::PreserveRecent),
            _ => Err(PackageError::invalid(
                "compaction strategy must be auto, manual, or preserve-recent",
            )),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
            Self::PreserveRecent => "preserve-recent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageEditRevision {
    pub message_id: String,
    pub revision: u32,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCliRequest {
    pub run_id: String,
    pub session_id: String,
    pub executable_path: String,
    pub compaction_strategy: CompactionStrategy,
    pub allow_message_edits: bool,
    pub argv: Vec<String>,
    pub prompt: String,
    pub env: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCliOutcome {
    pub pid: u32,
    pub stdout: String,
    pub stderr_logged_bytes: usize,
    pub exit_code: Option<i32>,
    pub tokens_before: u64,
    pub tokens_after: u64,
    pub mode: ExecutionMode,
}

/// Fail-closed executor contract for `pi-acp`.
pub trait ProviderCliExecutor: Send + Sync {
    fn mode(&self) -> ExecutionMode;
    fn run(&self, request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError>;
    fn cancel(&self, run_id: &str) -> Result<bool, PackageError>;
}

/// Detached executor returned when no runtime bridge is paired. Always fails closed.
#[derive(Clone, Copy, Debug, Default)]
pub struct DetachedProviderCliExecutor;

impl ProviderCliExecutor for DetachedProviderCliExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::RealRuntime
    }

    fn run(&self, _request: ProviderCliRequest) -> Result<ProviderCliOutcome, PackageError> {
        Err(PackageError::new(
            "EXECUTOR_UNAVAILABLE",
            "no runtime executor attached for pi-acp",
        ))
    }

    fn cancel(&self, _run_id: &str) -> Result<bool, PackageError> {
        Ok(false)
    }
}

pub fn validate_executable(path: &str) -> Result<(), PackageError> {
    if !is_safe_arg(path, 256) {
        return Err(PackageError::invalid("executable path is invalid"));
    }
    let base = path.rsplit(['/', '\\']).next().unwrap_or("");
    if ALLOWED_EXECUTABLES.contains(&base) {
        Ok(())
    } else {
        Err(PackageError::invalid(
            "executable must be an allowlisted pi binary",
        ))
    }
}

pub fn compaction_savings_percent(tokens_before: u64, tokens_after: u64) -> Option<u8> {
    if tokens_before == 0 {
        return None;
    }
    let saved = tokens_before.saturating_sub(tokens_after);
    Some(((saved as f64 / tokens_before as f64) * 100.0).round() as u8)
}

pub fn sanitize_env(env: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    env.iter()
        .filter(|(key, _)| {
            let upper = key.to_ascii_uppercase();
            !upper.contains("SECRET")
                && !upper.contains("TOKEN")
                && !upper.contains("PASSWORD")
                && !upper.contains("API_KEY")
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

pub struct PiProvider;

impl PiProvider {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn tool_run<E: ProviderCliExecutor>(
        executor: &E,
        run_id: &str,
        session_id: &str,
        executable_path: &str,
        allow_message_edits: bool,
        input: &Value,
        base_env: &BTreeMap<String, String>,
    ) -> Result<Value, PackageError> {
        if session_id.trim().is_empty() {
            return Err(PackageError::invalid("session_id is required"));
        }
        validate_executable(executable_path)?;
        let prompt = input
            .get("prompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if prompt.is_empty() || prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(PackageError::invalid(
                "prompt must be non-empty and at most 32768 characters",
            ));
        }
        let strategy = match input.get("compactionStrategy").and_then(Value::as_str) {
            Some(raw) => CompactionStrategy::parse(raw)?,
            None => CompactionStrategy::Auto,
        };

        let request = ProviderCliRequest {
            run_id: run_id.to_owned(),
            session_id: session_id.to_owned(),
            executable_path: executable_path.to_owned(),
            compaction_strategy: strategy,
            allow_message_edits,
            argv: vec![
                "acp".to_owned(),
                "--compaction".to_owned(),
                strategy.as_str().to_owned(),
            ],
            prompt: prompt.to_owned(),
            env: sanitize_env(base_env),
        };

        let outcome = executor.run(request)?;
        if outcome.stdout.len() > MAX_STDOUT_BYTES {
            return Err(PackageError::new(
                "OUTPUT_TOO_LARGE",
                "provider stdout exceeded limit",
            ));
        }

        Ok(json!({
            "runId": run_id,
            "sessionId": session_id,
            "scheme": ADAPTER_SCHEME,
            "compactionStrategy": strategy.as_str(),
            "allowMessageEdits": allow_message_edits,
            "output": outcome.stdout,
            "exitCode": outcome.exit_code,
            "savingsPercent": compaction_savings_percent(outcome.tokens_before, outcome.tokens_after),
            "stderrLoggedBytes": outcome.stderr_logged_bytes.min(MAX_STDERR_BYTES),
            "mode": outcome.mode,
        }))
    }

    pub fn diagnose(
        has_sessions_read: bool,
        has_process_launch: bool,
        executable_path: &str,
        strategy: &str,
    ) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !has_sessions_read {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_sessions_read_missing".to_owned(),
            });
        }
        if !has_process_launch {
            issues.push(DiagnosticIssue {
                code: "permission_revoked".to_owned(),
                message_key: "diag_process_launch_missing".to_owned(),
            });
        }
        if validate_executable(executable_path).is_err() {
            issues.push(DiagnosticIssue {
                code: "invalid_setting".to_owned(),
                message_key: "diag_executable_invalid".to_owned(),
            });
        }
        if CompactionStrategy::parse(strategy).is_err() {
            issues.push(DiagnosticIssue {
                code: "invalid_setting".to_owned(),
                message_key: "diag_strategy_invalid".to_owned(),
            });
        }
        issues
    }
}
