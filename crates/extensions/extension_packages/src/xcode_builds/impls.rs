use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.xcode";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolXcodeBuild", "toolXcodeStatus", "toolXcodeLastFailure"];
pub const MAX_SCHEME_LEN: usize = 128;
pub const MAX_DESTINATION_LEN: usize = 256;
pub const MAX_PROJECT_PATH_LEN: usize = 512;
pub const MAX_DIAGNOSTICS_DEFAULT: usize = 50;
pub const MAX_DIAGNOSTICS_CAP: usize = 200;

/// Error returned by `rox.xcode` validation, parsing, or executor operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XcodeError {
    pub code: &'static str,
    pub message: String,
}

impl XcodeError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn executor_unavailable() -> Self {
        Self::new(
            "executor_unavailable",
            "no macOS roxd runner is attached for xcodebuild execution",
        )
    }

    pub fn permission_denied(capability: &str) -> Self {
        Self::new(
            "permission_denied",
            format!("missing required capability: {capability}"),
        )
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }

    pub fn invalid_xcresult(message: impl Into<String>) -> Self {
        Self::new("invalid_xcresult", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }
}

impl fmt::Display for XcodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl Error for XcodeError {}

/// Supported Xcode build actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XcodeAction {
    Build,
    Test,
    Analyze,
    Clean,
}

/// Supported Xcode build configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum XcodeConfiguration {
    Debug,
    Release,
}

/// Lifecycle state of one Xcode build run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Unavailable,
}

/// Diagnostic severity parsed from an xcresult summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

/// One compiler, linker, or analyzer diagnostic extracted from xcresult JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XcodeDiagnostic {
    pub severity: DiagnosticSeverity,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// One failing test entry extracted from xcresult JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XcodeTestFailure {
    pub test_name: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// Parsed summary of an xcresult JSON payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XcresultSummary {
    pub status: String,
    pub error_count: usize,
    pub warning_count: usize,
    pub test_failure_count: usize,
    pub diagnostics: Vec<XcodeDiagnostic>,
    pub test_failures: Vec<XcodeTestFailure>,
    pub truncated: bool,
}

/// Validated build request passed to an [`XcodeExecutor`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRequest {
    pub scheme: String,
    pub action: XcodeAction,
    pub configuration: XcodeConfiguration,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_path: Option<String>,
}

/// Recorded build run metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRunRecord {
    pub run_id: String,
    pub session_id: String,
    pub request: BuildRequest,
    pub state: BuildState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<XcresultSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// Fail-closed executor contract implemented by a macOS `roxd` runner.
pub trait XcodeExecutor {
    fn is_available(&self) -> bool;

    fn execute_build(&mut self, request: &BuildRequest) -> Result<XcresultSummary, XcodeError>;
}

/// Default executor used when no macOS `roxd` runner is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableXcodeExecutor;

impl XcodeExecutor for UnavailableXcodeExecutor {
    fn is_available(&self) -> bool {
        false
    }

    fn execute_build(&mut self, _request: &BuildRequest) -> Result<XcresultSummary, XcodeError> {
        Err(XcodeError::executor_unavailable())
    }
}

/// Validate an Xcode scheme name, rejecting control characters, leading dashes,
/// and shell metacharacters.
pub fn validate_scheme(raw: &str) -> Result<String, XcodeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SCHEME_LEN {
        return Err(XcodeError::invalid_input(
            "scheme must be between 1 and 128 characters",
        ));
    }
    if trimmed.starts_with('-') {
        return Err(XcodeError::invalid_input("scheme must not start with '-'"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, ';' | '|' | '&' | '$' | '`' | '<' | '>' | '\n'))
    {
        return Err(XcodeError::invalid_input(
            "scheme contains disallowed control or shell characters",
        ));
    }
    Ok(trimmed.to_owned())
}

/// Validate an optional xcodebuild destination specifier.
pub fn validate_destination(raw: Option<&str>) -> Result<Option<String>, XcodeError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_DESTINATION_LEN {
        return Err(XcodeError::invalid_input(
            "destination exceeds 256 characters",
        ));
    }
    if trimmed.starts_with('-') {
        return Err(XcodeError::invalid_input(
            "destination must not start with '-'",
        ));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, ';' | '|' | '&' | '$' | '`' | '\n'))
    {
        return Err(XcodeError::invalid_input(
            "destination contains disallowed characters",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validate an optional relative or absolute project/workspace path without
/// traversal segments or NUL bytes.
pub fn validate_project_path(raw: Option<&str>) -> Result<Option<String>, XcodeError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > MAX_PROJECT_PATH_LEN {
        return Err(XcodeError::invalid_input(
            "projectPath exceeds 512 characters",
        ));
    }
    if trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(XcodeError::invalid_input(
            "projectPath contains control characters or NUL bytes",
        ));
    }
    if trimmed.contains("://") {
        return Err(XcodeError::invalid_input(
            "projectPath must be a local filesystem path",
        ));
    }
    for segment in trimmed.split(['/', '\\']) {
        if segment == ".." {
            return Err(XcodeError::invalid_input(
                "projectPath must not contain '..' traversal segments",
            ));
        }
    }
    Ok(Some(trimmed.to_owned()))
}

fn read_str(obj: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = obj.get(*key) {
            if let Some(s) = value.as_str() {
                if !s.is_empty() {
                    return Some(s.to_owned());
                }
            }
            if let Some(s) = value.get("_value").and_then(Value::as_str) {
                if !s.is_empty() {
                    return Some(s.to_owned());
                }
            }
        }
    }
    None
}

fn read_u32(obj: &Value, keys: &[&str]) -> Option<u32> {
    for key in keys {
        if let Some(value) = obj.get(*key) {
            if let Some(n) = value.as_u64() {
                return u32::try_from(n).ok();
            }
            if let Some(s) = value.get("_value").and_then(Value::as_str) {
                if let Ok(n) = s.parse::<u32>() {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn collect_array<'a>(value: &'a Value, path: &[&str]) -> &'a [Value] {
    let mut cursor = value;
    for key in path {
        match cursor.get(*key) {
            Some(next) => cursor = next,
            None => return &[],
        }
    }
    if let Some(arr) = cursor.as_array() {
        return arr.as_slice();
    }
    if let Some(arr) = cursor.get("_values").and_then(Value::as_array) {
        return arr.as_slice();
    }
    &[]
}

fn parse_diagnostic_entry(entry: &Value, severity: DiagnosticSeverity) -> Option<XcodeDiagnostic> {
    let message = read_str(entry, &["message", "issueType"])?;
    let file = read_str(entry, &["file", "documentLocationInCreatingWorkspace"]);
    let target = read_str(entry, &["target", "producingTarget"]);
    let line = read_u32(entry, &["line", "startingLineNumber"]);
    let column = read_u32(entry, &["column", "startingColumnNumber"]);
    Some(XcodeDiagnostic {
        severity,
        message,
        file,
        line,
        column,
        target,
    })
}

fn parse_test_failure_entry(entry: &Value) -> Option<XcodeTestFailure> {
    let test_name = read_str(entry, &["testName", "testCaseName", "name"])?;
    let message = read_str(entry, &["message", "failureMessage"])
        .unwrap_or_else(|| "test failure".to_owned());
    let suite = read_str(entry, &["suite", "testSuiteName"]);
    let file = read_str(entry, &["file", "documentLocationInCreatingWorkspace"]);
    let line = read_u32(entry, &["line", "startingLineNumber"]);
    Some(XcodeTestFailure {
        test_name,
        message,
        suite,
        file,
        line,
    })
}

/// Parse an xcresult JSON summary (supporting both `xcresulttool` nested shapes
/// and flat `{ errors, warnings, testFailures }` payloads) into bounded
/// diagnostics and test failures.
pub fn parse_xcresult_json(raw: &str, max_diagnostics: usize) -> Result<XcresultSummary, XcodeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(XcodeError::invalid_xcresult("xcresult JSON is empty"));
    }
    let root: Value = serde_json::from_str(trimmed)
        .map_err(|err| XcodeError::invalid_xcresult(format!("malformed xcresult JSON: {err}")))?;
    if !root.is_object() {
        return Err(XcodeError::invalid_xcresult(
            "xcresult JSON root must be an object",
        ));
    }

    let limit = max_diagnostics.clamp(1, MAX_DIAGNOSTICS_CAP);
    let mut diagnostics = Vec::new();
    let mut test_failures = Vec::new();

    for entry in collect_array(&root, &["issues", "errorSummaries"])
        .iter()
        .chain(collect_array(&root, &["errors"]).iter())
    {
        if let Some(diag) = parse_diagnostic_entry(entry, DiagnosticSeverity::Error) {
            diagnostics.push(diag);
        }
    }
    for entry in collect_array(&root, &["issues", "warningSummaries"])
        .iter()
        .chain(collect_array(&root, &["warnings"]).iter())
    {
        if let Some(diag) = parse_diagnostic_entry(entry, DiagnosticSeverity::Warning) {
            diagnostics.push(diag);
        }
    }
    for entry in collect_array(&root, &["issues", "testFailureSummaries"])
        .iter()
        .chain(collect_array(&root, &["testFailures"]).iter())
    {
        if let Some(failure) = parse_test_failure_entry(entry) {
            test_failures.push(failure);
        }
    }

    for action in collect_array(&root, &["actions"]) {
        for entry in collect_array(action, &["buildResult", "issues", "errorSummaries"]) {
            if let Some(diag) = parse_diagnostic_entry(entry, DiagnosticSeverity::Error) {
                diagnostics.push(diag);
            }
        }
        for entry in collect_array(action, &["buildResult", "issues", "warningSummaries"]) {
            if let Some(diag) = parse_diagnostic_entry(entry, DiagnosticSeverity::Warning) {
                diagnostics.push(diag);
            }
        }
        for entry in collect_array(action, &["actionResult", "issues", "testFailureSummaries"]) {
            if let Some(failure) = parse_test_failure_entry(entry) {
                test_failures.push(failure);
            }
        }
    }

    let error_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let test_failure_count = test_failures.len();

    let mut truncated = false;
    if diagnostics.len() > limit {
        diagnostics.truncate(limit);
        truncated = true;
    }
    if test_failures.len() > limit {
        test_failures.truncate(limit);
        truncated = true;
    }

    let status = read_str(&root, &["buildStatus", "status"]).unwrap_or_else(|| {
        if error_count > 0 || test_failure_count > 0 {
            "failed".to_owned()
        } else {
            "unknown".to_owned()
        }
    });

    Ok(XcresultSummary {
        status,
        error_count,
        warning_count,
        test_failure_count,
        diagnostics,
        test_failures,
        truncated,
    })
}

/// Service implementing the three `rox.xcode` server handlers.
pub struct XcodeBuildsService<E: XcodeExecutor> {
    executor: E,
    runs: BTreeMap<String, BuildRunRecord>,
    latest_run_by_session: BTreeMap<String, String>,
    next_seq: u64,
    max_diagnostics: usize,
}

impl Default for XcodeBuildsService<UnavailableXcodeExecutor> {
    fn default() -> Self {
        Self::new(UnavailableXcodeExecutor)
    }
}

impl<E: XcodeExecutor> XcodeBuildsService<E> {
    pub fn new(executor: E) -> Self {
        Self {
            executor,
            runs: BTreeMap::new(),
            latest_run_by_session: BTreeMap::new(),
            next_seq: 0,
            max_diagnostics: MAX_DIAGNOSTICS_DEFAULT,
        }
    }

    pub fn set_max_diagnostics(&mut self, max: usize) {
        self.max_diagnostics = max.clamp(1, MAX_DIAGNOSTICS_CAP);
    }

    /// Server handler `toolXcodeBuild`.
    pub fn tool_xcode_build(
        &mut self,
        session_id: &str,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, XcodeError> {
        if !has_sessions_read {
            return Err(XcodeError::permission_denied("sessions.read"));
        }
        let scheme_raw = input
            .get("scheme")
            .and_then(Value::as_str)
            .ok_or_else(|| XcodeError::invalid_input("scheme is required"))?;
        let scheme = validate_scheme(scheme_raw)?;
        let action = match input.get("action").and_then(Value::as_str) {
            None | Some("build") => XcodeAction::Build,
            Some("test") => XcodeAction::Test,
            Some("analyze") => XcodeAction::Analyze,
            Some("clean") => XcodeAction::Clean,
            Some(other) => {
                return Err(XcodeError::invalid_input(format!(
                    "unsupported action: {other}"
                )));
            }
        };
        let configuration = match input.get("configuration").and_then(Value::as_str) {
            None | Some("debug") => XcodeConfiguration::Debug,
            Some("release") => XcodeConfiguration::Release,
            Some(other) => {
                return Err(XcodeError::invalid_input(format!(
                    "unsupported configuration: {other}"
                )));
            }
        };
        let destination = validate_destination(input.get("destination").and_then(Value::as_str))?;
        let project_path =
            validate_project_path(input.get("projectPath").and_then(Value::as_str))?;

        if !has_process_launch {
            return Err(XcodeError::permission_denied("process.launch"));
        }

        let request = BuildRequest {
            scheme,
            action,
            configuration,
            destination,
            project_path,
        };

        self.next_seq += 1;
        let run_id = format!("xcode-run-{}", self.next_seq);

        if !self.executor.is_available() {
            let err = XcodeError::executor_unavailable();
            let record = BuildRunRecord {
                run_id: run_id.clone(),
                session_id: session_id.to_owned(),
                request,
                state: BuildState::Unavailable,
                summary: None,
                error_code: Some(err.code.to_owned()),
                error_message: Some(err.message.clone()),
            };
            self.runs.insert(run_id.clone(), record.clone());
            self.latest_run_by_session
                .insert(session_id.to_owned(), run_id);
            return Err(err);
        }

        match self.executor.execute_build(&request) {
            Ok(summary) => {
                let state = if summary.error_count > 0 || summary.test_failure_count > 0 {
                    BuildState::Failed
                } else {
                    BuildState::Succeeded
                };
                let record = BuildRunRecord {
                    run_id: run_id.clone(),
                    session_id: session_id.to_owned(),
                    request,
                    state,
                    summary: Some(summary),
                    error_code: None,
                    error_message: None,
                };
                self.runs.insert(run_id.clone(), record.clone());
                self.latest_run_by_session
                    .insert(session_id.to_owned(), run_id);
                Ok(serde_json::to_value(record).unwrap_or_else(|_| json!({})))
            }
            Err(err) => {
                let state = if err.code == "executor_unavailable" {
                    BuildState::Unavailable
                } else {
                    BuildState::Failed
                };
                let record = BuildRunRecord {
                    run_id: run_id.clone(),
                    session_id: session_id.to_owned(),
                    request,
                    state,
                    summary: None,
                    error_code: Some(err.code.to_owned()),
                    error_message: Some(err.message.clone()),
                };
                self.runs.insert(run_id.clone(), record);
                self.latest_run_by_session
                    .insert(session_id.to_owned(), run_id);
                Err(err)
            }
        }
    }

    /// Server handler `toolXcodeStatus`.
    pub fn tool_xcode_status(
        &self,
        session_id: &str,
        has_sessions_read: bool,
        input: &Value,
    ) -> Result<Value, XcodeError> {
        if !has_sessions_read {
            return Err(XcodeError::permission_denied("sessions.read"));
        }
        let requested_id = input.get("runId").and_then(Value::as_str);
        let run = match requested_id {
            Some(id) => self.runs.get(id).filter(|r| r.session_id == session_id),
            None => self
                .latest_run_by_session
                .get(session_id)
                .and_then(|id| self.runs.get(id)),
        };
        Ok(json!({
            "runnerAvailable": self.executor.is_available(),
            "run": run,
        }))
    }

    /// Server handler `toolXcodeLastFailure`.
    pub fn tool_xcode_last_failure(
        &self,
        session_id: &str,
        has_sessions_read: bool,
        input: &Value,
    ) -> Result<Value, XcodeError> {
        if !has_sessions_read {
            return Err(XcodeError::permission_denied("sessions.read"));
        }
        if let Some(raw_json) = input.get("xcresultJson").and_then(Value::as_str) {
            let summary = parse_xcresult_json(raw_json, self.max_diagnostics)?;
            return Ok(json!({
                "source": "xcresult_json",
                "summary": summary,
            }));
        }
        let run = match input.get("runId").and_then(Value::as_str) {
            Some(id) => self.runs.get(id).filter(|r| r.session_id == session_id),
            None => self
                .runs
                .values()
                .rev()
                .find(|r| r.session_id == session_id && r.state == BuildState::Failed),
        };
        let Some(record) = run else {
            return Err(XcodeError::not_found(
                "no failed Xcode build run recorded for this session",
            ));
        };
        Ok(json!({
            "source": "build_run",
            "runId": record.run_id,
            "state": record.state,
            "summary": record.summary,
            "errorCode": record.error_code,
            "errorMessage": record.error_message,
        }))
    }
}
