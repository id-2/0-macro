use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.workspaces";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolList", "toolSync"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceError {
    pub code: &'static str,
    pub detail: String,
}

impl WorkspaceError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for WorkspaceError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDisposition {
    FastForward,
    UpToDate,
    SkippedDirty,
    SkippedDiverged,
    SkippedDetached,
    BlockedPermission,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRepo {
    pub id: String,
    pub name: String,
    pub group: String,
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub detached: bool,
    pub dirty: bool,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlanRow {
    pub repo_id: String,
    pub name: String,
    pub branch: String,
    pub disposition: SyncDisposition,
}

pub fn validate_repo_path(path: &str) -> Result<(), WorkspaceError> {
    if path.is_empty()
        || path.contains('\0')
        || path.contains("..")
        || path.chars().any(char::is_control)
    {
        return Err(WorkspaceError::new(
            "invalid_path",
            "workspace path must not contain traversal or control characters",
        ));
    }
    Ok(())
}

pub fn plan_safe_sync(
    repos: &[WorkspaceRepo],
    skip_dirty: bool,
    can_launch: bool,
) -> Vec<SyncPlanRow> {
    repos
        .iter()
        .map(|repo| {
            let disposition = if !can_launch {
                SyncDisposition::BlockedPermission
            } else if repo.detached {
                SyncDisposition::SkippedDetached
            } else if repo.dirty && skip_dirty {
                SyncDisposition::SkippedDirty
            } else if repo.ahead > 0 && repo.behind > 0 {
                SyncDisposition::SkippedDiverged
            } else if repo.behind > 0 {
                SyncDisposition::FastForward
            } else {
                SyncDisposition::UpToDate
            };
            SyncPlanRow {
                repo_id: repo.id.clone(),
                name: repo.name.clone(),
                branch: repo.branch.clone(),
                disposition,
            }
        })
        .collect()
}

pub trait WorkspacesHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn list_repos(&self) -> Result<Vec<WorkspaceRepo>, WorkspaceError>;
    fn apply_fast_forward(&mut self, repo_id: &str) -> Result<(), WorkspaceError>;
}

pub struct WorkspacesService;

impl WorkspacesService {
    pub fn handle<H: WorkspacesHost>(
        host: &mut H,
        handler: &str,
        input: Value,
    ) -> Result<Value, WorkspaceError> {
        match handler {
            "toolList" => Self::tool_list(host, input),
            "toolSync" => Self::tool_sync(host, input),
            other => Err(WorkspaceError::new(
                "unknown_handler",
                format!("unsupported handler {other}"),
            )),
        }
    }

    pub fn tool_list<H: WorkspacesHost>(
        host: &H,
        input: Value,
    ) -> Result<Value, WorkspaceError> {
        if !host.has_permission("projects.read") {
            return Err(WorkspaceError::new(
                "permission_denied",
                "projects.read permission is required",
            ));
        }
        let group = input.get("group").and_then(Value::as_str).unwrap_or("all");
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let only_dirty = input
            .get("onlyDirty")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let repos = host.list_repos()?;
        for repo in &repos {
            validate_repo_path(&repo.path)?;
        }
        let filtered: Vec<WorkspaceRepo> = repos
            .into_iter()
            .filter(|repo| {
                if group != "all" && !group.is_empty() && repo.group != group {
                    return false;
                }
                if only_dirty && !repo.dirty {
                    return false;
                }
                if !query.is_empty() {
                    let matches = repo.name.to_ascii_lowercase().contains(&query)
                        || repo.branch.to_ascii_lowercase().contains(&query)
                        || repo.path.to_ascii_lowercase().contains(&query);
                    if !matches {
                        return false;
                    }
                }
                true
            })
            .collect();
        Ok(json!({
            "repos": filtered,
            "count": filtered.len()
        }))
    }

    pub fn tool_sync<H: WorkspacesHost>(
        host: &mut H,
        input: Value,
    ) -> Result<Value, WorkspaceError> {
        if !host.has_permission("projects.read") {
            return Err(WorkspaceError::new(
                "permission_denied",
                "projects.read permission is required",
            ));
        }
        let group = input.get("group").and_then(Value::as_str).unwrap_or("all");
        let dry_run = input
            .get("dryRun")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let skip_dirty = input
            .get("skipDirty")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let can_launch = host.has_permission("process.launch");
        let repos = host.list_repos()?;
        for repo in &repos {
            validate_repo_path(&repo.path)?;
        }
        let scoped: Vec<WorkspaceRepo> = repos
            .into_iter()
            .filter(|repo| group == "all" || group.is_empty() || repo.group == group)
            .collect();
        let plan = plan_safe_sync(&scoped, skip_dirty, can_launch);
        let mut applied = Vec::new();
        if !dry_run {
            if !can_launch {
                return Err(WorkspaceError::new(
                    "permission_denied",
                    "process.launch permission is required when dryRun is false",
                ));
            }
            for row in &plan {
                if row.disposition == SyncDisposition::FastForward {
                    host.apply_fast_forward(&row.repo_id)?;
                    applied.push(row.repo_id.clone());
                }
            }
        }
        Ok(json!({
            "dryRun": dry_run,
            "plan": plan,
            "applied": applied
        }))
    }
}
