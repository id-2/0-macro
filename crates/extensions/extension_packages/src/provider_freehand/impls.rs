use crate::provider_cli::{ExecutionMode, MAX_STDERR_BYTES, MAX_STDOUT_BYTES, is_safe_arg};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.provider-freehand";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = "freehand-acp";
pub const HANDLERS: &[&str] = &["adapterFreehand", "toolRun"];
pub const MAX_PROMPT_CHARS: usize = 32_768;
pub const ALLOWED_EXECUTABLES: &[&str] = &["freehand", "freehand.exe"];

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
pub enum FreehandStreamPhase {
    Init,
    Message,
    Tool,
    Status,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreehandStreamEvent {
    pub seq: u64,
    pub phase: FreehandStreamPhase,
    pub summary: String,
    pub at_ms: u64,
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
    pub protocol_version: String,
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
    pub events: Vec<FreehandStreamEvent>,
    pub mode: ExecutionMode,
}

/// Fail-closed executor contract for `freehand-acp`.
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
            "no runtime executor attached for freehand-acp",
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
            "executable must be an allowlisted freehand binary",
        ))
    }
}

pub fn validate_protocol_version(raw: &str) -> Result<String, PackageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 16 {
        return Err(PackageError::invalid("protocol version is invalid"));
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.is_empty()
        || parts.len() > 3
        || !parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(PackageError::invalid(
            "protocol version must be numeric (e.g. 1 or 1.2)",
        ));
    }
    Ok(trimmed.to_owned())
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

pub struct FreehandProvider;

impl FreehandProvider {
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
        let protocol_version = validate_protocol_version(
            input
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("1"),
        )?;

        let request = ProviderCliRequest {
            run_id: run_id.to_owned(),
            session_id: session_id.to_owned(),
            executable_path: executable_path.to_owned(),
            protocol_version: protocol_version.clone(),
            argv: vec![
                "acp".to_owned(),
                "--protocol".to_owned(),
                protocol_version.clone(),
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
            "protocolVersion": protocol_version,
            "output": outcome.stdout,
            "exitCode": outcome.exit_code,
            "eventCount": outcome.events.len(),
            "stderrLoggedBytes": outcome.stderr_logged_bytes.min(MAX_STDERR_BYTES),
            "mode": outcome.mode,
        }))
    }

    pub fn diagnose(
        has_sessions_read: bool,
        has_process_launch: bool,
        executable_path: &str,
        protocol_version: &str,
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
        if validate_protocol_version(protocol_version).is_err() {
            issues.push(DiagnosticIssue {
                code: "invalid_setting".to_owned(),
                message_key: "diag_protocol_invalid".to_owned(),
            });
        }
        issues
    }
}
