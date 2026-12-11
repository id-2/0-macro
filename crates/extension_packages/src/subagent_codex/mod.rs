//! Server module of `rox.subagent-codex` (dossier D08).
//!
//! Delegates one self-contained task to a fresh ephemeral `codex app-server --stdio`
//! process via the Rox `provider-cli` (`codex`) executor adapter, records lineage
//! via `acting_session_id`, cancels ONLY the delegated run on cancel, and grants
//! the child ZERO additional Rox data access.
//!
//! Adapted from `@deepseek-ai/dsh-subagent-codex` (MIT, Copyright (c) 2026
//! DeepSeek). Notices: `extensions/rox.subagent-codex/NOTICE`.

pub mod host;
mod impls;
#[cfg(test)]
mod test;
pub mod wire;

pub use impls::*;
