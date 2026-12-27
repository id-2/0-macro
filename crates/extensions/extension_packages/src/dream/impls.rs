//! Server handlers and nightly background task for `rox.dream`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.dream";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["nightlyDream", "toolStatus", "toolRun"];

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
#[serde(rename_all = "snake_case")]
pub enum DreamStatus {
    PendingReview,
    Applied,
    Discarded,
    Restored,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    pub id: String,
    pub entries: Vec<String>,
}

#[derive(Default)]
pub struct Dream {
    pub status: Option<DreamStatus>,
    pub current_entries: Vec<String>,
    pub candidate_entries: Vec<String>,
    pub backups: Vec<BackupSnapshot>,
    backup_seq: u64,
}

impl Dream {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn nightly_dream(&mut self) -> Result<Value, PackageError> {
        let mut deduped: Vec<String> = Vec::new();
        for entry in &self.current_entries {
            if !deduped.contains(entry) {
                deduped.push(entry.clone());
            }
        }
        let duplicates_removed = self.current_entries.len().saturating_sub(deduped.len());
        self.candidate_entries = deduped;
        self.status = Some(DreamStatus::PendingReview);
        Ok(json!({
            "status": DreamStatus::PendingReview,
            "duplicatesRemoved": duplicates_removed,
            "candidateCount": self.candidate_entries.len(),
        }))
    }

    pub fn tool_status(&self, input: &Value) -> Result<Value, PackageError> {
        Ok(json!({
            "projectId": input.get("projectId").and_then(Value::as_str),
            "status": self.status.unwrap_or(DreamStatus::PendingReview),
            "entryCount": self.current_entries.len(),
            "candidateCount": self.candidate_entries.len(),
            "backups": self.backups,
        }))
    }

    pub fn tool_run(&mut self, input: &Value) -> Result<Value, PackageError> {
        let mode = input
            .get("mode")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "missing mode"))?;
        match mode {
            "dry-run" => self.nightly_dream(),
            "apply" => {
                self.backup_seq += 1;
                let backup = BackupSnapshot {
                    id: format!("bkp-{}", self.backup_seq),
                    entries: self.current_entries.clone(),
                };
                self.backups.push(backup.clone());
                self.current_entries = self.candidate_entries.clone();
                self.status = Some(DreamStatus::Applied);
                Ok(json!({
                    "status": DreamStatus::Applied,
                    "backupId": backup.id,
                    "entryCount": self.current_entries.len(),
                }))
            }
            "discard" => {
                self.candidate_entries.clear();
                self.status = Some(DreamStatus::Discarded);
                Ok(json!({ "status": DreamStatus::Discarded }))
            }
            "restore" => {
                let backup_id = input
                    .get("backupId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| PackageError::new("invalid_input", "missing backupId"))?;
                let backup = self
                    .backups
                    .iter()
                    .find(|b| b.id == backup_id)
                    .ok_or_else(|| PackageError::new("not_found", "backup not found"))?;
                self.current_entries = backup.entries.clone();
                self.status = Some(DreamStatus::Restored);
                Ok(json!({
                    "status": DreamStatus::Restored,
                    "backupId": backup_id,
                    "entryCount": self.current_entries.len(),
                }))
            }
            _ => Err(PackageError::new("invalid_input", "unknown dream mode")),
        }
    }
}
