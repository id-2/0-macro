//! Server module of `rox.subagent-claude-code` (dossier D09).
//!
//! Delegates one self-contained task to a fresh non-persisted Claude Code run
//! via the Rox `provider-cli` (`claude`) adapter, records lineage via
//! `acting_session_id`, guarantees zero shared history and zero stderr leak
//! across delegations, returns a clear `SUBAGENT_NOT_SIGNED_IN` refusal on auth
//! failure, and grants ZERO additional Rox data access.
//!
//! Adapted from `@deepseek-ai/dsh-subagent-claude-code` (MIT, Copyright (c)
//! 2026 DeepSeek). Notices: `extensions/rox.subagent-claude-code/NOTICE`.

pub mod host;
mod impls;
pub mod stream;
#[cfg(test)]
mod test;

pub use impls::*;
