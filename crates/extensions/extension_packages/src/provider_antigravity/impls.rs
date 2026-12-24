use crate::provider_cli::{ExecutionMode, MAX_STDERR_BYTES, MAX_STDOUT_BYTES, is_safe_arg};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.provider-antigravity";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = "antigravity-acp";
pub const HANDLERS: &[&str] = &["adapterAntigravity", "toolRun"];
pub const MAX_PROMPT_CHARS: usize = 32_768;
pub const ALLOWED_EXECUTABLES: &[&str] = &["agy", "agy.exe", "antigravity", "antigravity.exe"];
pub const WARN_THRESHOLD_PCT: u8 = 80;
pub const CRITICAL_THRESHOLD_PCT: u8 = 95;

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
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
}

impl ReasoningEffort {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw.trim() {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            _ => Err(PackageError::invalid(
                "reasoning effort must be low, medium, or high",
            )),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuotaLevel {
    Normal,
    Warn,
    Critical,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub id: String,
    pub used_percent: Option<u8>,
    pub resets_at: Option<String>,
    pub level: QuotaLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompactionState {
    Idle,
    Scheduled,
    Compacted,
    Forked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionForkStatus {
    pub state: CompactionState,
    pub context_used_tokens: u64,
    pub context_limit_tokens: u64,
    pub fork_count: u32,
    pub forked_from_session_id: Option<String>,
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
    pub model: String,
    pub reasoning: ReasoningEffort,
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
    pub mode: ExecutionMode,
}

/// Fail-closed executor contract for `antigravity-acp`.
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
            "no runtime executor attached for antigravity-acp",
        ))
    }

    fn cancel(&self, _run_id: &str) -> Result<bool, PackageError> {
        Ok(false)
    }
}

pub fn classify_quota_level(used_percent: Option<u8>) -> QuotaLevel {
    match used_percent {
        None => QuotaLevel::Unknown,
        Some(v) if v >= CRITICAL_THRESHOLD_PCT => QuotaLevel::Critical,
        Some(v) if v >= WARN_THRESHOLD_PCT => QuotaLevel::Warn,
        Some(_) => QuotaLevel::Normal,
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
            "executable must be an allowlisted agy or antigravity binary",
        ))
    }
}

/// Strips credential-like variables before passing environment into the provider CLI.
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

pub fn build_quota_window(
    id: impl Into<String>,
    used_percent: Option<u8>,
    resets_at: Option<String>,
) -> QuotaWindow {
    let clamped = used_percent.map(|v| v.min(100));
    QuotaWindow {
        id: id.into(),
        used_percent: clamped,
        resets_at,
        level: classify_quota_level(clamped),
    }
}

pub struct AntigravityProvider;

impl AntigravityProvider {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn tool_run<E: ProviderCliExecutor>(
        executor: &E,
        run_id: &str,
        session_id: &str,
        executable_path: &str,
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
        let model = input
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("gemini-2.5-pro");
        if !is_safe_arg(model, 128) {
            return Err(PackageError::invalid("model identifier is invalid"));
        }
        let reasoning = match input.get("reasoning").and_then(Value::as_str) {
            Some(raw) => ReasoningEffort::parse(raw)?,
            None => ReasoningEffort::Medium,
        };

        let request = ProviderCliRequest {
            run_id: run_id.to_owned(),
            session_id: session_id.to_owned(),
            executable_path: executable_path.to_owned(),
            model: model.to_owned(),
            reasoning,
            argv: vec![
                "acp".to_owned(),
                "--model".to_owned(),
                model.to_owned(),
                "--reasoning".to_owned(),
                reasoning.as_str().to_owned(),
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
            "model": model,
            "reasoning": reasoning.as_str(),
            "output": outcome.stdout,
            "exitCode": outcome.exit_code,
            "stderrLoggedBytes": outcome.stderr_logged_bytes.min(MAX_STDERR_BYTES),
            "mode": outcome.mode,
        }))
    }

    pub fn diagnose(
        has_sessions_read: bool,
        has_process_launch: bool,
        executable_path: &str,
        reasoning: &str,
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
        if ReasoningEffort::parse(reasoning).is_err() {
            issues.push(DiagnosticIssue {
                code: "invalid_setting".to_owned(),
                message_key: "diag_reasoning_invalid".to_owned(),
            });
        }
        issues
    }
}
