//! Server module for `rox.agent-graph` (dossier B09, version 0.1.1).
//!
//! Handles server-side graph lifecycle events (`session.opened`,
//! `session.turn-started`, `session.turn-finished`, `session.closed`,
//! `task.linked`), maintaining an idempotent, visibility-checked lineage index
//! in package storage without exposing hidden sessions or branches.
//!
//! Adapted from nathancolgate/bb-plugin-agent-graph (MIT, Copyright (c) 2026
//! Nathan Colgate) at commit da50e63e063a147aa57041aa9e4664cc4e2f6406.
//! Notices: `extensions/rox.agent-graph/NOTICE`.

pub mod host;
mod impls;
pub mod reducer;
#[cfg(test)]
mod test;

pub use impls::*;
