//! D07 `rox.gitlab-merge-requests` («Панель GitLab») — server module.
//!
//! Adapted from `deepseek-ai/deepseek-harness` (`packages/experimental/forge-bundle` and
//! `packages/experimental/forge-gitlab`, commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`,
//! MIT, Copyright (c) 2026 DeepSeek).
//! Reads GitLab merge requests, version-pinned diffs, and CI pipeline jobs using an opaque
//! `secrets.use` [`SecretRef`] through [`OpaqueSecretVault`] (never handling plaintext tokens),
//! and shares the SINGLE [`SharedWorktreeRegistry`] provider with D06 (`rox.git-worktrees`).

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
