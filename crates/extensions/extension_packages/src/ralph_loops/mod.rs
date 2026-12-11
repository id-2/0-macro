//! Server module of `rox.ralph-loops` (dossier D10).
//!
//! Runs a host-owned fresh-agent Ralph loop: starts one brand-new isolated
//! subagent session per round (with `acting_session_id` lineage and `ralph`
//! hidden so nested loops are impossible), enforces the global round ceiling,
//! validates bounded structured handoff reports, and supports early stop,
//! `diagnose`, `on_disable`, and `delete_data`.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-ralph-bundle` and
//! `@deepseek-ai/dsh-tool-ralph` (MIT, Copyright (c) 2026 DeepSeek).
//! Notices: `extensions/rox.ralph-loops/NOTICE`.

pub mod host;
mod impls;
pub mod report;
#[cfg(test)]
mod test;

pub use impls::*;
