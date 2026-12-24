use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

pub const PACKAGE_ID: &str = "rox.automation-groups";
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationState {
    Active,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationItem {
    pub id: String,
    pub name: String,
    pub state: AutomationState,
    pub run_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationGroup {
    pub id: String,
    pub name: String,
    pub items: Vec<AutomationItem>,
}

#[derive(Default)]
pub struct GroupStore {
    groups: Mutex<BTreeMap<String, AutomationGroup>>,
}

impl GroupStore {
    pub fn seed_group(&self, group: AutomationGroup) -> Result<(), PackageError> {
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        guard.insert(group.id.clone(), group);
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<AutomationGroup>, PackageError> {
        let guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        Ok(guard.values().cloned().collect())
    }

    pub fn create_group(
        &self,
        group_id: Option<String>,
        name: String,
    ) -> Result<AutomationGroup, PackageError> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PackageError::new("invalid_input", "name is required"));
        }
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        let id = group_id.unwrap_or_else(|| format!("grp-{}", guard.len() + 1));
        let group = AutomationGroup {
            id: id.clone(),
            name: clean.to_owned(),
            items: Vec::new(),
        };
        guard.insert(id, group.clone());
        Ok(group)
    }

    pub fn rename_group(
        &self,
        group_id: &str,
        name: String,
    ) -> Result<AutomationGroup, PackageError> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(PackageError::new("invalid_input", "name is required"));
        }
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        let group = guard
            .get_mut(group_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown group {group_id}")))?;
        group.name = clean.to_owned();
        Ok(group.clone())
    }

    pub fn move_item(
        &self,
        automation_id: &str,
        target_group_id: &str,
    ) -> Result<(), PackageError> {
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        if !guard.contains_key(target_group_id) {
            return Err(PackageError::new(
                "not_found",
                format!("unknown target group {target_group_id}"),
            ));
        }
        let mut extracted: Option<AutomationItem> = None;
        for group in guard.values_mut() {
            if let Some(pos) = group.items.iter().position(|item| item.id == automation_id) {
                extracted = Some(group.items.remove(pos));
                break;
            }
        }
        let item = extracted.ok_or_else(|| {
            PackageError::new("not_found", format!("unknown automation {automation_id}"))
        })?;
        if let Some(target) = guard.get_mut(target_group_id) {
            target.items.push(item);
        }
        Ok(())
    }

    pub fn set_group_state(
        &self,
        group_id: &str,
        state: AutomationState,
    ) -> Result<usize, PackageError> {
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        let group = guard
            .get_mut(group_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown group {group_id}")))?;
        for item in &mut group.items {
            item.state = state;
        }
        Ok(group.items.len())
    }

    pub fn run_all(&self, group_id: &str) -> Result<Vec<String>, PackageError> {
        let mut guard = self
            .groups
            .lock()
            .map_err(|_| PackageError::new("internal", "group lock poisoned"))?;
        let group = guard
            .get_mut(group_id)
            .ok_or_else(|| PackageError::new("not_found", format!("unknown group {group_id}")))?;
        let mut triggered = Vec::new();
        for item in &mut group.items {
            if item.state == AutomationState::Active {
                item.run_count += 1;
                triggered.push(item.id.clone());
            }
        }
        Ok(triggered)
    }

    pub fn clear(&self) -> usize {
        match self.groups.lock() {
            Ok(mut guard) => {
                let count = guard.len();
                guard.clear();
                count
            }
            Err(_) => 0,
        }
    }
}

pub trait AutomationGroupsHost {
    fn store(&self) -> &GroupStore;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManageGroupsInput {
    action: String,
    group_id: Option<String>,
    name: Option<String>,
    automation_id: Option<String>,
    target_group_id: Option<String>,
}

pub struct AutomationGroups;

impl AutomationGroups {
    pub const HANDLERS: &'static [&'static str] = &["toolManageGroups"];

    pub fn call_tool<H: AutomationGroupsHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "manage" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let parsed: ManageGroupsInput = serde_json::from_value(input.clone())
            .map_err(|err| PackageError::new("invalid_input", err.to_string()))?;

        match parsed.action.as_str() {
            "list" => Ok(json!({ "groups": host.store().list()? })),
            "create_group" => {
                let name = parsed
                    .name
                    .ok_or_else(|| PackageError::new("invalid_input", "name is required"))?;
                let group = host.store().create_group(parsed.group_id, name)?;
                Ok(json!({ "group": group }))
            }
            "rename_group" => {
                let group_id = parsed
                    .group_id
                    .ok_or_else(|| PackageError::new("invalid_input", "groupId is required"))?;
                let name = parsed
                    .name
                    .ok_or_else(|| PackageError::new("invalid_input", "name is required"))?;
                let group = host.store().rename_group(&group_id, name)?;
                Ok(json!({ "group": group }))
            }
            "move_item" => {
                let automation_id = parsed.automation_id.ok_or_else(|| {
                    PackageError::new("invalid_input", "automationId is required")
                })?;
                let target_group_id = parsed.target_group_id.ok_or_else(|| {
                    PackageError::new("invalid_input", "targetGroupId is required")
                })?;
                host.store().move_item(&automation_id, &target_group_id)?;
                Ok(json!({ "moved": automation_id, "targetGroupId": target_group_id }))
            }
            "pause_all" | "resume_all" => {
                let group_id = parsed
                    .group_id
                    .ok_or_else(|| PackageError::new("invalid_input", "groupId is required"))?;
                let state = if parsed.action == "pause_all" {
                    AutomationState::Paused
                } else {
                    AutomationState::Active
                };
                let affected = host.store().set_group_state(&group_id, state)?;
                Ok(json!({ "groupId": group_id, "state": state, "affected": affected }))
            }
            "run_all" => {
                let group_id = parsed
                    .group_id
                    .ok_or_else(|| PackageError::new("invalid_input", "groupId is required"))?;
                let triggered = host.store().run_all(&group_id)?;
                Ok(json!({ "groupId": group_id, "triggered": triggered }))
            }
            other => Err(PackageError::new(
                "invalid_input",
                format!("unsupported action {other}"),
            )),
        }
    }

    pub fn delete_data<H: AutomationGroupsHost>(host: &H) -> usize {
        host.store().clear()
    }
}
