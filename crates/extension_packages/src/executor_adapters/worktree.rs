//! Single shared `git-worktree` executor provider registry & Git runner for
//! D06 (`rox.git-worktrees`) and D07 (`rox.gitlab-merge-requests`).
//!
//! Ported Git command sequence and error semantics from
//! `deepseek-ai/deepseek-harness` (`packages/experimental/worktree/src/index.ts`,
//! MIT, Copyright (c) 2026 DeepSeek).

use super::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Result of entering or creating a Git worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeHandle {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub base_commit: Option<String>,
    pub repository_root: PathBuf,
    pub created: bool,
}

/// Result of exiting a Git worktree back to the source checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitedWorktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub base_commit: Option<String>,
    pub repository_root: PathBuf,
}

/// Configuration for the shared worktree provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeConfig {
    pub directory: String,
    pub name_prefix: String,
    pub retain_on_archive: bool,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
}

impl Default for WorktreeConfig {
    fn default() -> Self {
        Self {
            directory: ".agents/worktrees".to_owned(),
            name_prefix: "rox-".to_owned(),
            retain_on_archive: true,
            timeout_ms: 300_000,
            max_output_bytes: 65_536,
        }
    }
}

/// Active session state tracked by the single shared worktree provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionWorktreeState {
    pub current_cwd: PathBuf,
    pub repository_root: PathBuf,
    pub entered: Option<WorktreeHandle>,
}

/// Audit log record emitted on worktree creation and entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeLogEntry {
    pub kind: String,
    pub session_id: String,
    pub path: PathBuf,
    pub branch: Option<String>,
    pub base_commit: Option<String>,
    pub repository_root: PathBuf,
}

/// Single Git worktree provider instance shared across packages in one profile.
#[derive(Debug)]
pub struct SharedWorktreeProvider {
    pub scheme: String,
    pub config: WorktreeConfig,
    sessions: BTreeMap<String, SessionWorktreeState>,
    journal: Vec<WorktreeLogEntry>,
    git_invocations: usize,
}

impl SharedWorktreeProvider {
    pub fn new(config: WorktreeConfig) -> Self {
        Self {
            scheme: "git-worktree".to_owned(),
            config,
            sessions: BTreeMap::new(),
            journal: Vec::new(),
            git_invocations: 0,
        }
    }

    pub fn git_invocations(&self) -> usize {
        self.git_invocations
    }

    pub fn journal(&self) -> &[WorktreeLogEntry] {
        &self.journal
    }

    /// Registers a session's starting working directory.
    pub fn bind_session(&mut self, session_id: &str, repository_root: impl AsRef<Path>) {
        let root = std::fs::canonicalize(repository_root.as_ref())
            .unwrap_or_else(|_| repository_root.as_ref().to_path_buf());
        self.sessions.insert(
            session_id.to_owned(),
            SessionWorktreeState {
                current_cwd: root.clone(),
                repository_root: root,
                entered: None,
            },
        );
    }

    pub fn session_cwd(&self, session_id: &str) -> Option<&Path> {
        self.sessions
            .get(session_id)
            .map(|s| s.current_cwd.as_path())
    }

    /// Validates a worktree/branch name against traversal, dot segments, and leading dashes.
    pub fn validate_worktree_name(name: &str) -> Result<(), ExecutorError> {
        if name.is_empty()
            || name.len() > 80
            || name.starts_with('-')
            || name.contains("..")
            || name.contains('/')
            || name.contains('\\')
            || name.contains('\0')
            || name.ends_with('.')
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeInvalidArgument,
                "invalid worktree name",
            ));
        }
        Ok(())
    }

    /// Validates the relative worktree container directory (no `..` or absolute paths).
    pub fn validate_container_dir(dir: &str) -> Result<(), ExecutorError> {
        if dir.is_empty()
            || Path::new(dir).is_absolute()
            || dir
                .split('/')
                .any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeInvalidArgument,
                "invalid worktree directory setting",
            ));
        }
        Ok(())
    }

    /// Runs `git` with hooks and fsmonitor disabled and `GIT_NO_LAZY_FETCH=1`.
    fn run_git(&mut self, cwd: &Path, args: &[&str]) -> Result<String, ExecutorError> {
        self.git_invocations += 1;
        let output = Command::new("git")
            .current_dir(cwd)
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .arg("-c")
            .arg("core.hooksPath=/dev/null")
            .arg("-c")
            .arg("core.fsmonitor=false")
            .args(args)
            .output()
            .map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::WorktreeCommandFailed,
                    format!("failed to invoke git: {err}"),
                )
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeCommandFailed,
                format!("git exited with {}: {}", output.status, stderr.trim()),
            ));
        }
        let mut stdout = output.stdout;
        if stdout.len() > self.config.max_output_bytes {
            stdout.truncate(self.config.max_output_bytes);
        }
        Ok(String::from_utf8_lossy(&stdout).trim().to_owned())
    }

    /// Enters an existing named worktree, or creates one if `from` is absent and it does not exist.
    pub fn enter_or_create(
        &mut self,
        session_id: &str,
        name: Option<&str>,
        from: Option<&str>,
        has_process_launch: bool,
        has_files_write: bool,
    ) -> Result<WorktreeHandle, ExecutorError> {
        if !has_process_launch || !has_files_write {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "process.launch and files.write grants are required before invoking git",
            ));
        }
        Self::validate_container_dir(&self.config.directory)?;
        let Some(state) = self.sessions.get(session_id).cloned() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "session has no bound repository checkout",
            ));
        };

        let resolved_name = match name {
            Some(n) => {
                Self::validate_worktree_name(n)?;
                n.to_owned()
            }
            None => format!("{}{}", self.config.name_prefix, self.journal.len() + 1),
        };
        if let Some(rev) = from
            && (rev.is_empty() || rev.starts_with('-') || rev.contains('\0') || rev.contains('\n'))
        {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeInvalidArgument,
                "invalid start revision",
            ));
        }

        let target_path = state
            .repository_root
            .join(&self.config.directory)
            .join(&resolved_name);

        // If `name` was supplied without `from` and the worktree already exists, enter it.
        if name.is_some() && from.is_none() && target_path.exists() {
            let branch = self
                .run_git(&target_path, &["rev-parse", "--abbrev-ref", "HEAD"])
                .ok()
                .filter(|b| b != "HEAD");
            let base_commit = self.run_git(&target_path, &["rev-parse", "HEAD"]).ok();
            let handle = WorktreeHandle {
                path: target_path.clone(),
                branch: branch.clone(),
                base_commit: base_commit.clone(),
                repository_root: state.repository_root.clone(),
                created: false,
            };
            if let Some(s) = self.sessions.get_mut(session_id) {
                s.current_cwd = target_path.clone();
                s.entered = Some(handle.clone());
            }
            self.journal.push(WorktreeLogEntry {
                kind: "worktree_entered".to_owned(),
                session_id: session_id.to_owned(),
                path: target_path,
                branch,
                base_commit,
                repository_root: state.repository_root,
            });
            return Ok(handle);
        }

        if target_path.exists() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeAlreadyExists,
                "a worktree directory with this name already exists",
            ));
        }

        // Check if branch already exists.
        let branch_ref = format!("refs/heads/{resolved_name}");
        if self
            .run_git(
                &state.repository_root,
                &["show-ref", "--verify", "--quiet", &branch_ref],
            )
            .is_ok()
        {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeAlreadyExists,
                "a branch with this name already exists",
            ));
        }

        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::WorktreeCommandFailed,
                    format!("cannot create worktree container directory: {err}"),
                )
            })?;
        }

        let start_rev = from.unwrap_or("HEAD");
        let base_commit = self.run_git(&state.repository_root, &["rev-parse", start_rev])?;
        let target_str = target_path.to_string_lossy().into_owned();
        self.run_git(
            &state.repository_root,
            &[
                "worktree",
                "add",
                "--no-checkout",
                "-b",
                &resolved_name,
                &target_str,
                &base_commit,
            ],
        )?;
        self.run_git(
            &target_path,
            &[
                "-c",
                "filter.lfs.smudge=",
                "-c",
                "filter.lfs.process=",
                "reset",
                "--hard",
                "--no-recurse-submodules",
                &base_commit,
            ],
        )?;

        let handle = WorktreeHandle {
            path: target_path.clone(),
            branch: Some(resolved_name.clone()),
            base_commit: Some(base_commit.clone()),
            repository_root: state.repository_root.clone(),
            created: true,
        };
        if let Some(s) = self.sessions.get_mut(session_id) {
            s.current_cwd = target_path.clone();
            s.entered = Some(handle.clone());
        }
        self.journal.push(WorktreeLogEntry {
            kind: "worktree_created".to_owned(),
            session_id: session_id.to_owned(),
            path: target_path,
            branch: Some(resolved_name),
            base_commit: Some(base_commit),
            repository_root: state.repository_root,
        });
        Ok(handle)
    }

    /// Returns the session working directory to the source checkout while preserving the worktree.
    pub fn exit(&mut self, session_id: &str) -> Result<ExitedWorktree, ExecutorError> {
        let Some(state) = self.sessions.get_mut(session_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeNotEntered,
                "session is not inside a worktree",
            ));
        };
        let Some(entered) = state.entered.take() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::WorktreeNotEntered,
                "session is not inside a worktree",
            ));
        };
        state.current_cwd = state.repository_root.clone();
        Ok(ExitedWorktree {
            path: entered.path,
            branch: entered.branch,
            base_commit: entered.base_commit,
            repository_root: entered.repository_root,
        })
    }

    /// Lists active worktree paths reported by `git worktree list --porcelain`.
    pub fn list(&mut self, session_id: &str) -> Result<Vec<String>, ExecutorError> {
        let Some(state) = self.sessions.get(session_id).cloned() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::ExecutorUnavailable,
                "session has no bound repository checkout",
            ));
        };
        let raw = self.run_git(&state.repository_root, &["worktree", "list", "--porcelain"])?;
        Ok(raw
            .lines()
            .filter_map(|line| line.strip_prefix("worktree ").map(str::to_owned))
            .collect())
    }
}

/// Profile-scoped reference-counted registry guaranteeing at most ONE `git-worktree`
/// provider per profile even when both D06 (`rox.git-worktrees`) and D07
/// (`rox.gitlab-merge-requests`) are enabled simultaneously.
#[derive(Debug, Default)]
pub struct SharedWorktreeRegistry {
    providers: BTreeMap<String, (BTreeSet<String>, SharedWorktreeProvider)>,
}

impl SharedWorktreeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires the single `git-worktree` provider for `(profile_id, owner_package_id)`.
    /// Reuses the existing provider if another package in the same profile already registered it.
    pub fn acquire(
        &mut self,
        profile_id: &str,
        owner_package_id: &str,
        config: WorktreeConfig,
    ) -> &mut SharedWorktreeProvider {
        let entry = self
            .providers
            .entry(profile_id.to_owned())
            .or_insert_with(|| (BTreeSet::new(), SharedWorktreeProvider::new(config)));
        entry.0.insert(owner_package_id.to_owned());
        &mut entry.1
    }

    /// Releases an owner package's hold on the shared provider.
    /// Removes the provider only when the last owner disables.
    pub fn release(&mut self, profile_id: &str, owner_package_id: &str) {
        if let Some((owners, _)) = self.providers.get_mut(profile_id) {
            owners.remove(owner_package_id);
            if owners.is_empty() {
                self.providers.remove(profile_id);
            }
        }
    }

    /// Returns the number of registered `git-worktree` providers in `profile_id` (always 0 or 1).
    pub fn provider_count(&self, profile_id: &str) -> usize {
        usize::from(self.providers.contains_key(profile_id))
    }

    /// Returns the set of owner package ids currently holding the provider in `profile_id`.
    pub fn owners(&self, profile_id: &str) -> BTreeSet<String> {
        self.providers
            .get(profile_id)
            .map(|(owners, _)| owners.clone())
            .unwrap_or_default()
    }

    pub fn provider_mut(&mut self, profile_id: &str) -> Option<&mut SharedWorktreeProvider> {
        self.providers.get_mut(profile_id).map(|(_, p)| p)
    }
}
