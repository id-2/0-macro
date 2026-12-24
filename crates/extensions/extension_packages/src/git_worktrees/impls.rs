use crate::executor_adapters::worktree::{
    ExitedWorktree, SharedWorktreeRegistry, WorktreeConfig, WorktreeHandle,
};
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Package identifier used as owner key in [`SharedWorktreeRegistry`].
pub const PACKAGE_ID: &str = "rox.git-worktrees";

/// Shared `executorAdapter.scheme` matching `roxd` Contract 17.5.
pub const WORKTREE_PROVIDER_SCHEME: &str = "git-worktree";

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &["toolEnterWorktree", "toolExitWorktree", "worktreeAdapter"];

/// Summary of one Git worktree matching `roxd` Contract 17.5 `WorktreeEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeEntry {
    pub path: String,
    pub head: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// Worktree lease request matching `roxd` Contract 17.5 `WorktreeRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum WorktreeLeaseRequest {
    #[serde(rename_all = "camelCase")]
    Create {
        repo_root: String,
        name: String,
        base_ref: String,
    },
    #[serde(rename_all = "camelCase")]
    List { repo_root: String },
    #[serde(rename_all = "camelCase")]
    Remove { force: bool },
}

/// Worktree lease response matching `roxd` Contract 17.5 `WorktreeResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum WorktreeLeaseResponse {
    #[serde(rename_all = "camelCase")]
    Created {
        path: String,
        head: String,
    },
    #[serde(rename_all = "camelCase")]
    Listed {
        worktrees: Vec<WorktreeEntry>,
    },
    Removed,
}

/// Validates `roxd` Contract 17.5 worktree name rule: `^[a-z0-9][a-z0-9-]{0,62}$`.
pub fn is_valid_roxd_worktree_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    let first_ok = bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit();
    first_ok
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Rejects option injection and control/range characters in `base_ref` (`roxd` Contract 17.5).
pub fn is_valid_roxd_base_ref(base_ref: &str) -> bool {
    !base_ref.is_empty()
        && base_ref.len() <= 256
        && !base_ref.starts_with('-')
        && !base_ref.contains("..")
        && base_ref
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'~' && b != b'^' && b != b':')
}

fn run_safe_git(cwd: &Path, args: &[&str]) -> Result<String, ExecutorError> {
    let output = Command::new("git")
        .arg("-c")
        .arg("core.hooksPath=/dev/null")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes")
        .output()
        .map_err(|err| {
            ExecutorError::new(ExecutorErrorCode::ExecutorUnavailable, err.to_string())
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(ExecutorError::new(
            ExecutorErrorCode::WorktreeCommandFailed,
            stderr,
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn parse_porcelain_worktrees(raw: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut cur_path: Option<String> = None;
    let mut cur_head: Option<String> = None;
    let mut cur_branch: Option<String> = None;
    for line in raw.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if let (Some(path), Some(head)) = (cur_path.take(), cur_head.take()) {
                entries.push(WorktreeEntry {
                    path,
                    head,
                    branch: cur_branch.take(),
                });
            }
            cur_branch = None;
            continue;
        }
        if let Some(p) = line.strip_prefix("worktree ") {
            cur_path = Some(p.to_owned());
        } else if let Some(h) = line.strip_prefix("HEAD ") {
            cur_head = Some(h.to_owned());
        } else if let Some(b) = line.strip_prefix("branch ") {
            cur_branch = Some(b.to_owned());
        }
    }
    entries
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnterWorktreeInput {
    pub name: Option<String>,
    pub from: Option<String>,
}

/// Caller context for worktree tool execution.
#[derive(Debug, Clone)]
pub struct WorktreeCaller {
    pub profile_id: String,
    pub session_id: String,
    pub has_process_launch: bool,
    pub has_files_write: bool,
}

/// Package controller for `rox.git-worktrees`.
#[derive(Debug)]
pub struct GitWorktreesPackage {
    profile_id: String,
    config: WorktreeConfig,
    enabled: bool,
    preferences_kv: BTreeMap<String, String>,
    session_worktrees: BTreeMap<String, (PathBuf, PathBuf)>,
}

impl GitWorktreesPackage {
    pub fn new(profile_id: impl Into<String>, config: WorktreeConfig) -> Self {
        Self {
            profile_id: profile_id.into(),
            config,
            enabled: false,
            preferences_kv: BTreeMap::new(),
            session_worktrees: BTreeMap::new(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables D06 in `registry`, acquiring the single shared `git-worktree` provider.
    pub fn enable(&mut self, registry: &mut SharedWorktreeRegistry) {
        registry.acquire(&self.profile_id, PACKAGE_ID, self.config.clone());
        self.enabled = true;
    }

    /// Disables D06: removes D06's tools and releases D06's reference on the shared provider.
    /// Existing worktree checkouts and Git branches are preserved on disk.
    pub fn disable(&mut self, registry: &mut SharedWorktreeRegistry) {
        self.enabled = false;
        registry.release(&self.profile_id, PACKAGE_ID);
    }

    /// `delete-data`: disables D06 and wipes package-local preferences without deleting Git branches.
    pub fn delete_data(&mut self, registry: &mut SharedWorktreeRegistry) {
        self.disable(registry);
        self.preferences_kv.clear();
    }

    /// Returns active model-facing tool ids (2 while enabled, 0 while disabled).
    pub fn active_tools(&self) -> Vec<&'static str> {
        if self.enabled {
            vec!["enter-worktree", "exit-worktree"]
        } else {
            Vec::new()
        }
    }

    pub fn bind_session(
        &self,
        registry: &mut SharedWorktreeRegistry,
        session_id: &str,
        repo_root: impl AsRef<Path>,
    ) -> Result<(), ExecutorError> {
        let Some(provider) = registry.provider_mut(&self.profile_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "worktree provider is not active",
            ));
        };
        provider.bind_session(session_id, repo_root);
        Ok(())
    }

    /// Executes `enter_worktree` through the shared worktree provider.
    pub fn enter_worktree(
        &mut self,
        registry: &mut SharedWorktreeRegistry,
        caller: &WorktreeCaller,
        input: EnterWorktreeInput,
    ) -> Result<WorktreeHandle, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "rox.git-worktrees is disabled",
            ));
        }
        if caller.profile_id != self.profile_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "profile mismatch",
            ));
        }
        let Some(provider) = registry.provider_mut(&self.profile_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "worktree provider is unavailable",
            ));
        };
        let handle = provider.enter_or_create(
            &caller.session_id,
            input.name.as_deref(),
            input.from.as_deref(),
            caller.has_process_launch,
            caller.has_files_write,
        )?;
        if let Some(branch) = &handle.branch {
            self.preferences_kv
                .insert(format!("last-branch:{}", caller.session_id), branch.clone());
        }
        Ok(handle)
    }

    /// Executes `exit_worktree` through the shared worktree provider.
    pub fn exit_worktree(
        &self,
        registry: &mut SharedWorktreeRegistry,
        caller: &WorktreeCaller,
    ) -> Result<ExitedWorktree, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "rox.git-worktrees is disabled",
            ));
        }
        if caller.profile_id != self.profile_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "profile mismatch",
            ));
        }
        let Some(provider) = registry.provider_mut(&self.profile_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "worktree provider is unavailable",
            ));
        };
        provider.exit(&caller.session_id)
    }

    pub fn last_branch(&self, session_id: &str) -> Option<&str> {
        self.preferences_kv
            .get(&format!("last-branch:{session_id}"))
            .map(String::as_str)
    }

    /// Executes a `roxd` Contract 17.5 worktree lease request through the shared provider.
    pub fn execute_worktree_lease(
        &mut self,
        registry: &mut SharedWorktreeRegistry,
        caller: &WorktreeCaller,
        request: WorktreeLeaseRequest,
    ) -> Result<WorktreeLeaseResponse, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "rox.git-worktrees is disabled",
            ));
        }
        if caller.profile_id != self.profile_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "profile mismatch",
            ));
        }
        match request {
            WorktreeLeaseRequest::Create {
                repo_root,
                name,
                base_ref,
            } => {
                if !is_valid_roxd_worktree_name(&name) {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "worktree name must match ^[a-z0-9][a-z0-9-]{0,62}$",
                    ));
                }
                if !is_valid_roxd_base_ref(&base_ref) {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "invalid git baseRef",
                    ));
                }
                let _ = repo_root;
                let handle = self.enter_worktree(
                    registry,
                    caller,
                    EnterWorktreeInput {
                        name: Some(name),
                        from: Some(base_ref),
                    },
                )?;
                self.session_worktrees.insert(
                    caller.session_id.clone(),
                    (handle.repository_root.clone(), handle.path.clone()),
                );
                Ok(WorktreeLeaseResponse::Created {
                    path: handle.path.to_string_lossy().into_owned(),
                    head: handle.base_commit.unwrap_or_default(),
                })
            }
            WorktreeLeaseRequest::List { repo_root } => {
                if !caller.has_process_launch {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "process.launch grant is required",
                    ));
                }
                let raw =
                    run_safe_git(Path::new(&repo_root), &["worktree", "list", "--porcelain"])?;
                Ok(WorktreeLeaseResponse::Listed {
                    worktrees: parse_porcelain_worktrees(&raw),
                })
            }
            WorktreeLeaseRequest::Remove { force } => {
                if force {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "force worktree removal is forbidden in v0.1",
                    ));
                }
                if !caller.has_process_launch || !caller.has_files_write {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "process.launch and files.write grants are required",
                    ));
                }
                let Some((repo_root, wt_path)) =
                    self.session_worktrees.get(&caller.session_id).cloned()
                else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::WorktreeNotFound,
                        "no worktree owned by this session",
                    ));
                };
                let status = run_safe_git(&wt_path, &["status", "--porcelain"])?;
                if !status.is_empty() {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::RevisionConflict,
                        "refusing to remove dirty worktree",
                    ));
                }
                let wt_str = wt_path.to_string_lossy().into_owned();
                run_safe_git(&repo_root, &["worktree", "remove", "--", &wt_str])?;
                self.session_worktrees.remove(&caller.session_id);
                Ok(WorktreeLeaseResponse::Removed)
            }
        }
    }
}
