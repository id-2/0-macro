//! Server handlers for `rox.harness`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.harness";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolStatus", "toolEval"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiagStatus {
    Ok,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeCapability {
    pub runtime_id: String,
    pub tools: bool,
    pub streaming: bool,
    pub sandbox: bool,
    pub status: DiagStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalSuite {
    pub suite: String,
    pub passed: u32,
    pub total: u32,
    pub status: DiagStatus,
}

#[derive(Default)]
pub struct HarnessOps {
    runtimes: Vec<RuntimeCapability>,
    suites: Vec<EvalSuite>,
}

impl HarnessOps {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_runtime(&mut self, runtime: RuntimeCapability) {
        self.runtimes.push(runtime);
    }

    pub fn add_suite(&mut self, suite: EvalSuite) {
        self.suites.push(suite);
    }

    pub fn tool_status(&self, input: &Value) -> Result<Value, PackageError> {
        let filter_id = input.get("runtimeId").and_then(Value::as_str);
        let runtimes: Vec<&RuntimeCapability> = self
            .runtimes
            .iter()
            .filter(|r| filter_id.is_none_or(|id| r.runtime_id == id))
            .collect();
        Ok(json!({ "runtimes": runtimes }))
    }

    pub fn tool_eval(&self, input: &Value) -> Result<Value, PackageError> {
        let suite_filter = input.get("suite").and_then(Value::as_str);
        let suites: Vec<Value> = self
            .suites
            .iter()
            .filter(|s| suite_filter.is_none_or(|name| s.suite == name))
            .map(|s| {
                let pass_rate = if s.total == 0 {
                    0
                } else {
                    ((u64::from(s.passed) * 100) + u64::from(s.total) / 2) / u64::from(s.total)
                };
                json!({
                    "suite": s.suite,
                    "passed": s.passed,
                    "total": s.total,
                    "passRatePercent": pass_rate,
                    "status": s.status,
                })
            })
            .collect();
        Ok(json!({
            "sessionId": input.get("sessionId").and_then(Value::as_str),
            "suites": suites,
        }))
    }
}
