use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

pub const PACKAGE_ID: &str = "rox.agent-checklists";
pub const VERSION: &str = "0.1.0";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub id: String,
    pub label: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistSnapshot {
    pub scope_id: String,
    pub items: Vec<ChecklistItem>,
    pub done_count: usize,
    pub total_count: usize,
}

#[derive(Default)]
pub struct ChecklistStore {
    scopes: Mutex<BTreeMap<String, Vec<ChecklistItem>>>,
}

impl ChecklistStore {
    fn snapshot_for(scope_id: &str, items: &[ChecklistItem]) -> ChecklistSnapshot {
        let done_count = items.iter().filter(|item| item.done).count();
        ChecklistSnapshot {
            scope_id: scope_id.to_owned(),
            items: items.to_vec(),
            done_count,
            total_count: items.len(),
        }
    }

    pub fn list(&self, scope_id: &str) -> Result<ChecklistSnapshot, PackageError> {
        let guard = self
            .scopes
            .lock()
            .map_err(|_| PackageError::new("internal", "checklist lock poisoned"))?;
        let items = guard.get(scope_id).map(Vec::as_slice).unwrap_or(&[]);
        Ok(Self::snapshot_for(scope_id, items))
    }

    pub fn add(
        &self,
        scope_id: &str,
        item_id: Option<String>,
        label: String,
    ) -> Result<ChecklistSnapshot, PackageError> {
        let clean_label = label.trim();
        if clean_label.is_empty() {
            return Err(PackageError::new("invalid_input", "label is required"));
        }
        let mut guard = self
            .scopes
            .lock()
            .map_err(|_| PackageError::new("internal", "checklist lock poisoned"))?;
        let list = guard.entry(scope_id.to_owned()).or_default();
        let id = item_id.unwrap_or_else(|| format!("chk-{}", list.len() + 1));
        if let Some(existing) = list.iter_mut().find(|item| item.id == id) {
            existing.label = clean_label.to_owned();
        } else {
            list.push(ChecklistItem {
                id,
                label: clean_label.to_owned(),
                done: false,
            });
        }
        Ok(Self::snapshot_for(scope_id, list))
    }

    pub fn toggle(
        &self,
        scope_id: &str,
        item_id: &str,
        done: Option<bool>,
    ) -> Result<ChecklistSnapshot, PackageError> {
        let mut guard = self
            .scopes
            .lock()
            .map_err(|_| PackageError::new("internal", "checklist lock poisoned"))?;
        let list = guard
            .get_mut(scope_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown scope {scope_id}")))?;
        let item = list
            .iter_mut()
            .find(|item| item.id == item_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown item {item_id}")))?;
        item.done = done.unwrap_or(!item.done);
        Ok(Self::snapshot_for(scope_id, list))
    }

    pub fn remove(&self, scope_id: &str, item_id: &str) -> Result<ChecklistSnapshot, PackageError> {
        let mut guard = self
            .scopes
            .lock()
            .map_err(|_| PackageError::new("internal", "checklist lock poisoned"))?;
        let list = guard
            .get_mut(scope_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown scope {scope_id}")))?;
        list.retain(|item| item.id != item_id);
        Ok(Self::snapshot_for(scope_id, list))
    }

    pub fn clear(&self) -> usize {
        match self.scopes.lock() {
            Ok(mut guard) => {
                let count = guard.values().map(Vec::len).sum();
                guard.clear();
                count
            }
            Err(_) => 0,
        }
    }
}

pub trait AgentChecklistsHost {
    fn store(&self) -> &ChecklistStore;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateChecklistInput {
    action: String,
    scope_id: String,
    item_id: Option<String>,
    label: Option<String>,
    done: Option<bool>,
}

pub struct AgentChecklists;

impl AgentChecklists {
    pub const HANDLERS: &'static [&'static str] = &["toolUpdateChecklist"];

    pub fn call_tool<H: AgentChecklistsHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "update" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let parsed: UpdateChecklistInput = serde_json::from_value(input.clone())
            .map_err(|err| PackageError::new("invalid_input", err.to_string()))?;
        let scope_id = parsed.scope_id.trim();
        if scope_id.is_empty() {
            return Err(PackageError::new("invalid_input", "scopeId is required"));
        }

        let snap = match parsed.action.as_str() {
            "list" => host.store().list(scope_id)?,
            "add" => {
                let label = parsed
                    .label
                    .ok_or_else(|| PackageError::new("invalid_input", "label is required"))?;
                host.store().add(scope_id, parsed.item_id, label)?
            }
            "toggle" => {
                let item_id = parsed
                    .item_id
                    .ok_or_else(|| PackageError::new("invalid_input", "itemId is required"))?;
                host.store().toggle(scope_id, &item_id, parsed.done)?
            }
            "remove" => {
                let item_id = parsed
                    .item_id
                    .ok_or_else(|| PackageError::new("invalid_input", "itemId is required"))?;
                host.store().remove(scope_id, &item_id)?
            }
            other => {
                return Err(PackageError::new(
                    "invalid_input",
                    format!("unsupported action {other}"),
                ));
            }
        };
        Ok(json!(snap))
    }

    pub fn delete_data<H: AgentChecklistsHost>(host: &H) -> usize {
        host.store().clear()
    }
}
