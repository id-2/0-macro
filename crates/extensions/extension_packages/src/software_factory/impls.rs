//! Server handlers for `rox.factory`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.factory";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolBoard", "toolAssign", "toolVerdict"];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FactoryRole {
    Planner,
    Builder,
    Qa,
    Designer,
    Reviewer,
    Security,
}

impl FactoryRole {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "planner" => Ok(Self::Planner),
            "builder" => Ok(Self::Builder),
            "qa" => Ok(Self::Qa),
            "designer" => Ok(Self::Designer),
            "reviewer" => Ok(Self::Reviewer),
            "security" => Ok(Self::Security),
            _ => Err(PackageError::new("invalid_input", "unknown factory role")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictOutcome {
    Approved,
    ChangesRequested,
    Blocked,
}

impl VerdictOutcome {
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "approved" => Ok(Self::Approved),
            "changes_requested" => Ok(Self::ChangesRequested),
            "blocked" => Ok(Self::Blocked),
            _ => Err(PackageError::new(
                "invalid_input",
                "unknown verdict outcome",
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FactoryTask {
    pub id: String,
    pub title: String,
    pub role: FactoryRole,
    pub blocked: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerdictEntry {
    pub id: String,
    pub task_id: String,
    pub pr_ref: String,
    pub role: FactoryRole,
    pub outcome: VerdictOutcome,
    pub note: String,
}

#[derive(Default)]
pub struct SoftwareFactory {
    tasks: BTreeMap<String, FactoryTask>,
    verdicts: Vec<VerdictEntry>,
    verdict_seq: u64,
}

impl SoftwareFactory {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_task(&mut self, task: FactoryTask) {
        self.tasks.insert(task.id.clone(), task);
    }

    pub fn tool_board(&self, input: &Value) -> Result<Value, PackageError> {
        let role_filter = match input.get("role").and_then(Value::as_str) {
            None | Some("all") => None,
            Some(raw) => Some(FactoryRole::parse(raw)?),
        };
        let blocked_only = input
            .get("blockedOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let items: Vec<&FactoryTask> = self
            .tasks
            .values()
            .filter(|t| role_filter.is_none_or(|r| t.role == r))
            .filter(|t| !blocked_only || t.blocked)
            .collect();

        Ok(json!({
            "tasks": items,
            "verdicts": self.verdicts,
        }))
    }

    pub fn tool_assign(&mut self, input: &Value) -> Result<Value, PackageError> {
        let task_id = input
            .get("taskId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing taskId"))?;
        let role_raw = input
            .get("role")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing role"))?;
        let role = FactoryRole::parse(role_raw)?;
        let task = self
            .tasks
            .get_mut(task_id)
            .ok_or_else(|| PackageError::new("not_found", "factory task not found"))?;
        task.role = role;
        if let Some(blocked) = input.get("blocked").and_then(Value::as_bool) {
            task.blocked = blocked;
        }
        if let Some(reason) = input.get("blockedReason").and_then(Value::as_str) {
            task.blocked_reason = if reason.trim().is_empty() {
                None
            } else {
                Some(reason.to_owned())
            };
        }
        serde_json::to_value(task).map_err(|e| PackageError::new("internal", e.to_string()))
    }

    pub fn tool_verdict(&mut self, input: &Value) -> Result<Value, PackageError> {
        let task_id = input
            .get("taskId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing taskId"))?;
        let pr_ref = input
            .get("prRef")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing prRef"))?;
        let role = FactoryRole::parse(
            input
                .get("role")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing role"))?,
        )?;
        let outcome = VerdictOutcome::parse(
            input
                .get("outcome")
                .and_then(Value::as_str)
                .ok_or_else(|| PackageError::new("invalid_input", "missing outcome"))?,
        )?;
        if !self.tasks.contains_key(task_id) {
            return Err(PackageError::new("not_found", "factory task not found"));
        }
        let note = input
            .get("note")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();

        self.verdict_seq += 1;
        let entry = VerdictEntry {
            id: format!("vrd-{}", self.verdict_seq),
            task_id: task_id.to_owned(),
            pr_ref: pr_ref.to_owned(),
            role,
            outcome,
            note,
        };
        if outcome == VerdictOutcome::Blocked
            && let Some(task) = self.tasks.get_mut(task_id)
        {
            task.blocked = true;
            task.blocked_reason = if entry.note.is_empty() {
                None
            } else {
                Some(entry.note.clone())
            };
        }
        self.verdicts.push(entry.clone());
        serde_json::to_value(entry).map_err(|e| PackageError::new("internal", e.to_string()))
    }
}
