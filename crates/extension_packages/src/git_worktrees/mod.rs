//! D06 `rox.git-worktrees` («Рабочие копии Git») — server & `roxd` `worktree` adapter module.
//!
//! Adapted from `deepseek-ai/deepseek-harness` (`packages/experimental/tool-worktree` and
//! `packages/experimental/worktree`, commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT,
//! Copyright (c) 2026 DeepSeek).
//! Registers and uses the SINGLE shared [`SharedWorktreeRegistry`] provider per profile so
//! enabling D06 alongside D07 (`rox.gitlab-merge-requests`) registers exactly 1 provider.

use crate::executor_adapters::worktree::{
    ExitedWorktree, SharedWorktreeRegistry, WorktreeConfig, WorktreeHandle,
};
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Package identifier used as owner key in [`SharedWorktreeRegistry`].
pub const PACKAGE_ID: &str = "rox.git-worktrees";

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &["toolEnterWorktree", "toolExitWorktree", "worktreeAdapter"];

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
}

impl GitWorktreesPackage {
    pub fn new(profile_id: impl Into<String>, config: WorktreeConfig) -> Self {
        Self {
            profile_id: profile_id.into(),
            config,
            enabled: false,
            preferences_kv: BTreeMap::new(),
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
}

#[cfg(test)]
mod test;
