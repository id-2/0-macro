//! Server module of `rox.agent.session-collab` (dossier D14).
//!
//! Provides view-only, limited-write, and fork sharing on top of Rox session
//! sharing and `entity_access`:
//! - `View` (view-only) refuses writes (`write_refused`) and forks unless
//!   `allow_fork` is explicitly enabled (`fork_refused`).
//! - `Write` (limited write) allows prompt submission gated by Rox owner approval.
//! - Revocation immediately closes active viewer streams and blocks re-entry.
//! - Every grant, refusal, fork, and revoke writes a sanitized audit record.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-experimental-liveshare` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.agent.session-collab/NOTICE`.

pub mod audit;
pub mod fork;
pub mod host;
mod impls;
pub mod policy;
pub mod shares;
#[cfg(test)]
mod test;

pub use impls::*;
