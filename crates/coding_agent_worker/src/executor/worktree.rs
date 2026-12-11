//! Single shared Git worktree executor provider (`worktree`, Contract §17.5; D06 + D07).
//!
//! Enforces:
//! - One shared provider instance per runtime (`WORKTREE_PROVIDER_SCHEME = "git-worktree"`):
//!   both D06 (`rox.git-worktrees`) and D07 (`rox.gitlab-merge-requests`) bind to this
//!   single provider without duplicate registration (Scenario X2).
//! - Worktree names match `^[a-z0-9][a-z0-9-]{0,62}$`.
//! - Worktree path is always `<repoRoot>/.agents/worktrees/<name>` inside the lease `PathPrefix`.
//! - Git runs with hooks and `core.fsmonitor` disabled (`-c core.hooksPath=/dev/null -c core.fsmonitor=false`).
//! - Removal refuses `force == true` (`invalid_input`) and refuses dirty worktrees (`resource_busy`).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_runtime_protocol::domain::schema::executor::{
    ExecutorErrorCode, LeaseKey, WorktreeEntry, WorktreeRequest, WorktreeResponse,
};

use crate::executor::files::resolve_confined_path;

/// Shared `executorAdapter.scheme` slot owned by the single Git worktree provider.
pub const WORKTREE_PROVIDER_SCHEME: &str = "git-worktree";

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Single-slot provider registry proving D06 and D07 share one provider without duplicates.
#[derive(Debug, Default)]
pub struct WorktreeProviderRegistry {
    registered_scheme: Option<String>,
    consumers: BTreeSet<String>,
}

impl WorktreeProviderRegistry {
    /// Register a package (e.g. `rox.git-worktrees` or `rox.gitlab-merge-requests`)
    /// as a consumer of the single shared Git worktree provider.
    ///
    /// Guarantees `provider_count() == 1` even when multiple packages register.
    pub fn bind_consumer(&mut self, package_id: impl Into<String>) -> &'static str {
        if self.registered_scheme.is_none() {
            self.registered_scheme = Some(WORKTREE_PROVIDER_SCHEME.to_owned());
        }
        self.consumers.insert(package_id.into());
        WORKTREE_PROVIDER_SCHEME
    }

    /// Number of registered worktree providers (always 0 or 1; never > 1).
    #[must_use]
    pub fn provider_count(&self) -> usize {
        usize::from(self.registered_scheme.is_some())
    }

    /// Bound package ids sharing this provider.
    #[must_use]
    pub fn consumers(&self) -> &BTreeSet<String> {
        &self.consumers
    }
}

/// Low-level Git runner port so tests can either run real `git` or inject a fake.
pub trait GitWorktreeRunner: Send + Sync {
    /// Create a new worktree at `worktree_path` from `base_ref`, returning the `HEAD` SHA.
    fn create(
        &mut self,
        repo_root: &Path,
        worktree_path: &Path,
        base_ref: &str,
    ) -> AdapterResult<String>;

    /// List worktrees under `repo_root`.
    fn list(&mut self, repo_root: &Path) -> AdapterResult<Vec<WorktreeEntry>>;

    /// Check whether `worktree_path` has uncommitted changes or untracked files.
    fn is_dirty(&mut self, worktree_path: &Path) -> AdapterResult<bool>;

    /// Remove a clean worktree (never passes `--force`).
    fn remove(&mut self, repo_root: &Path, worktree_path: &Path) -> AdapterResult<()>;
}

/// Production `git` CLI runner with hooks and `core.fsmonitor` disabled (Contract §17.5).
#[derive(Debug, Default)]
pub struct RealGitWorktreeRunner;

impl RealGitWorktreeRunner {
    fn run_git(cwd: &Path, args: &[&str]) -> AdapterResult<String> {
        let output = Command::new("git")
            .arg("-c")
            .arg("core.hooksPath=/dev/null")
            .arg("-c")
            .arg("core.fsmonitor=false")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes")
            .output()
            .map_err(|err| (ExecutorErrorCode::ExecutorUnavailable, err.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err((ExecutorErrorCode::HostUnavailable, stderr));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

impl GitWorktreeRunner for RealGitWorktreeRunner {
    fn create(
        &mut self,
        repo_root: &Path,
        worktree_path: &Path,
        base_ref: &str,
    ) -> AdapterResult<String> {
        if let Some(parent) = worktree_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| (ExecutorErrorCode::HostUnavailable, err.to_string()))?;
        }
        let path_str = worktree_path.to_string_lossy();
        Self::run_git(
            repo_root,
            &["worktree", "add", "--detach", "--", &path_str, base_ref],
        )?;
        Self::run_git(worktree_path, &["rev-parse", "HEAD"])
    }

    fn list(&mut self, repo_root: &Path) -> AdapterResult<Vec<WorktreeEntry>> {
        let raw = Self::run_git(repo_root, &["worktree", "list", "--porcelain"])?;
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
        Ok(entries)
    }

    fn is_dirty(&mut self, worktree_path: &Path) -> AdapterResult<bool> {
        let out = Self::run_git(worktree_path, &["status", "--porcelain"])?;
        Ok(!out.is_empty())
    }

    fn remove(&mut self, repo_root: &Path, worktree_path: &Path) -> AdapterResult<()> {
        let path_str = worktree_path.to_string_lossy();
        Self::run_git(repo_root, &["worktree", "remove", "--", &path_str])?;
        Ok(())
    }
}

/// Deterministic in-memory Git worktree runner for offline tests.
#[derive(Debug, Default)]
pub struct InMemoryGitWorktreeRunner {
    worktrees: HashMap<PathBuf, FakeWorktreeState>,
}

#[derive(Debug, Clone)]
struct FakeWorktreeState {
    repo_root: PathBuf,
    head: String,
    branch: Option<String>,
    dirty: bool,
}

impl InMemoryGitWorktreeRunner {
    /// Mark a simulated worktree dirty (to test `resource_busy` refusal on remove).
    pub fn set_dirty(&mut self, worktree_path: &Path, dirty: bool) {
        if let Some(wt) = self.worktrees.get_mut(worktree_path) {
            wt.dirty = dirty;
        }
    }
}

impl GitWorktreeRunner for InMemoryGitWorktreeRunner {
    fn create(
        &mut self,
        repo_root: &Path,
        worktree_path: &Path,
        base_ref: &str,
    ) -> AdapterResult<String> {
        if self.worktrees.contains_key(worktree_path) {
            return Err((
                ExecutorErrorCode::ResourceBusy,
                "worktree path already exists".to_owned(),
            ));
        }
        let head = format!("deadbeef{:0>32}", base_ref.len());
        self.worktrees.insert(
            worktree_path.to_path_buf(),
            FakeWorktreeState {
                repo_root: repo_root.to_path_buf(),
                head: head.clone(),
                branch: Some(base_ref.to_owned()),
                dirty: false,
            },
        );
        Ok(head)
    }

    fn list(&mut self, repo_root: &Path) -> AdapterResult<Vec<WorktreeEntry>> {
        let mut out: Vec<WorktreeEntry> = self
            .worktrees
            .iter()
            .filter(|(_, state)| state.repo_root == repo_root)
            .map(|(path, state)| WorktreeEntry {
                path: path.to_string_lossy().into_owned(),
                head: state.head.clone(),
                branch: state.branch.clone(),
            })
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn is_dirty(&mut self, worktree_path: &Path) -> AdapterResult<bool> {
        Ok(self
            .worktrees
            .get(worktree_path)
            .is_some_and(|state| state.dirty))
    }

    fn remove(&mut self, _repo_root: &Path, worktree_path: &Path) -> AdapterResult<()> {
        self.worktrees.remove(worktree_path).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "worktree not found".to_owned(),
            )
        })?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct BoundWorktree {
    repo_root: PathBuf,
    worktree_path: PathBuf,
}

/// Single shared Git worktree provider adapter.
pub struct SharedWorktreeProvider<R: GitWorktreeRunner = RealGitWorktreeRunner> {
    registry: WorktreeProviderRegistry,
    runner: R,
    leases: HashMap<LeaseKey, BoundWorktree>,
}

impl<R: GitWorktreeRunner> SharedWorktreeProvider<R> {
    /// Create the single shared worktree provider.
    #[must_use]
    pub fn new(runner: R) -> Self {
        Self {
            registry: WorktreeProviderRegistry::default(),
            runner,
            leases: HashMap::new(),
        }
    }

    /// Borrow the provider registry (single-slot proof for D06 + D07).
    #[must_use]
    pub fn registry(&self) -> &WorktreeProviderRegistry {
        &self.registry
    }

    /// Mutably borrow the provider registry to register package consumers.
    pub fn registry_mut(&mut self) -> &mut WorktreeProviderRegistry {
        &mut self.registry
    }

    /// Borrow the underlying Git runner.
    pub fn runner_mut(&mut self) -> &mut R {
        &mut self.runner
    }

    /// Cleanup hook invoked when a worktree lease stops or expires.
    ///
    /// Dirty worktrees are left untouched (returns `Err(ResourceBusy)`) so
    /// uncommitted user work is never destroyed silently.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) -> AdapterResult<()> {
        let Some(bound) = self.leases.get(lease_key).cloned() else {
            return Ok(());
        };
        if self.runner.is_dirty(&bound.worktree_path)? {
            return Err((
                ExecutorErrorCode::ResourceBusy,
                "refusing to remove dirty worktree".to_owned(),
            ));
        }
        self.runner.remove(&bound.repo_root, &bound.worktree_path)?;
        self.leases.remove(lease_key);
        Ok(())
    }

    /// Execute one worktree operation strictly within `prefix_root`.
    pub fn execute(
        &mut self,
        lease_key: &LeaseKey,
        prefix_root: &Path,
        request: WorktreeRequest,
    ) -> AdapterResult<WorktreeResponse> {
        let canonical_prefix = std::fs::canonicalize(prefix_root).map_err(|_| {
            (
                ExecutorErrorCode::PermissionDenied,
                "worktree path prefix is not readable".to_owned(),
            )
        })?;

        match request {
            WorktreeRequest::Create {
                repo_root,
                name,
                base_ref,
            } => {
                if !is_valid_worktree_name(&name) {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "worktree name must match ^[a-z0-9][a-z0-9-]{0,62}$".to_owned(),
                    ));
                }
                if !is_valid_base_ref(&base_ref) {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "invalid git baseRef".to_owned(),
                    ));
                }
                if self.leases.contains_key(lease_key) {
                    return Err((
                        ExecutorErrorCode::ResourceBusy,
                        "lease already owns a worktree".to_owned(),
                    ));
                }

                let canonical_repo = resolve_confined_path(&canonical_prefix, &repo_root, true)?;
                let target_rel = format!(".agents/worktrees/{name}");
                let worktree_path = resolve_confined_path(&canonical_repo, &target_rel, false)?;
                if !worktree_path.starts_with(&canonical_prefix) {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "worktree path escapes lease prefix".to_owned(),
                    ));
                }

                let head = self
                    .runner
                    .create(&canonical_repo, &worktree_path, &base_ref)?;
                let path_str = worktree_path.to_string_lossy().into_owned();
                self.leases.insert(
                    lease_key.clone(),
                    BoundWorktree {
                        repo_root: canonical_repo,
                        worktree_path,
                    },
                );
                Ok(WorktreeResponse::Created {
                    path: path_str,
                    head,
                })
            }
            WorktreeRequest::List { repo_root } => {
                let canonical_repo = resolve_confined_path(&canonical_prefix, &repo_root, true)?;
                let worktrees = self.runner.list(&canonical_repo)?;
                Ok(WorktreeResponse::Listed { worktrees })
            }
            WorktreeRequest::Remove { force } => {
                if force {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "force worktree removal is forbidden in v0.1".to_owned(),
                    ));
                }
                if !self.leases.contains_key(lease_key) {
                    return Err((
                        ExecutorErrorCode::LeaseStale,
                        "no worktree owned by this lease".to_owned(),
                    ));
                }
                self.cleanup_lease(lease_key)?;
                Ok(WorktreeResponse::Removed)
            }
        }
    }
}

/// Validate Contract §17.5 worktree name rule: `^[a-z0-9][a-z0-9-]{0,62}$`.
#[must_use]
pub fn is_valid_worktree_name(name: &str) -> bool {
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

/// Reject option injection and control characters in `base_ref`.
#[must_use]
pub fn is_valid_base_ref(base_ref: &str) -> bool {
    !base_ref.is_empty()
        && base_ref.len() <= 256
        && !base_ref.starts_with('-')
        && !base_ref.contains("..")
        && base_ref
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'~' && b != b'^' && b != b':')
}
