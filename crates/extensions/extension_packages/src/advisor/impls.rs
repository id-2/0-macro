//! Server handlers for `rox.advisor`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.advisor";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolReview"];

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
pub enum FindingSeverity {
    Blocker,
    Concern,
    Note,
}

impl FindingSeverity {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "blocker" => Ok(Self::Blocker),
            "concern" => Ok(Self::Concern),
            "note" => Ok(Self::Note),
            _ => Err(PackageError::new("invalid_input", "unknown severity")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub severity: FindingSeverity,
    pub location: String,
    pub title: String,
    pub detail: String,
    pub dismissed: bool,
}

#[derive(Default)]
pub struct Advisor {
    findings: Vec<Finding>,
}

impl Advisor {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_finding(&mut self, finding: Finding) {
        self.findings.push(finding);
    }

    pub fn tool_review(&self, input: &Value) -> Result<Value, PackageError> {
        let filter = match input.get("severityFilter").and_then(Value::as_str) {
            None | Some("all") => None,
            Some(raw) => Some(FindingSeverity::parse(raw)?),
        };
        let filtered: Vec<&Finding> = self
            .findings
            .iter()
            .filter(|f| filter.is_none_or(|sev| f.severity == sev))
            .collect();
        let blockers = filtered
            .iter()
            .filter(|f| f.severity == FindingSeverity::Blocker && !f.dismissed)
            .count();
        Ok(json!({
            "sessionId": input.get("sessionId").and_then(Value::as_str),
            "openBlockers": blockers,
            "findings": filtered,
        }))
    }
}
