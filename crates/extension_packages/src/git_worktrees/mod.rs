//! D06 `rox.git-worktrees` («Рабочие копии Git») — server & `roxd` `worktree` adapter module.
//!
//! Adapted from `deepseek-ai/deepseek-harness` (`packages/experimental/tool-worktree` and
//! `packages/experimental/worktree`, commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT,
//! Copyright (c) 2026 DeepSeek).
//! Registers and uses the SINGLE shared [`SharedWorktreeRegistry`] provider per profile so
//! enabling D06 alongside D07 (`rox.gitlab-merge-requests`) registers exactly 1 provider.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
