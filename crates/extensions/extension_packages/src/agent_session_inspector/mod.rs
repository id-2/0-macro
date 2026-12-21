//! Server module for `rox.agent-session-inspector` (dossier D13, version 0.1.1).
//!
//! Provides the read-only `inspect-session` tool over Rox's redacted journal
//! projection with strict `entity_access` checking (foreign sessions return an
//! access refusal and zero events), deep structural secret stripping, failure
//! location by event, and per-turn statistics.
//!
//! Package ID normalized from dossier `rox.agent.session-inspector` to
//! `rox.agent-session-inspector` per P2 `PackageId` single-dot rule.
//! Rewritten from the design of @deepseek-ai/dsh-experimental-inspector-profile
//! (MIT, Copyright (c) 2026 DeepSeek) at commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8.
//! Notices: `extensions/rox.agent-session-inspector/NOTICE`.

pub mod host;
mod impls;
pub mod model;
pub mod redact;
#[cfg(test)]
mod test;

pub use impls::*;
