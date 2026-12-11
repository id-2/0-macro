//! Server module of the built-in package `rox.work-progress` (dossier D01).
//!
//! The agent publishes a task tree for its session and updates task status. The
//! module stores one storage value per task (`tree/<sessionId>/<taskId>`) and one
//! index per session (`meta/<sessionId>`), mirrors the ACP plan of the session
//! into the tree on `session.plan-updated`, and writes timed reports through one
//! `model.complete` call per due report.
//!
//! Every effect goes through [`Host`]. The module never reads a table, a raw
//! session log or a secret, and holds no state between calls. All data is
//! package data of `(profile_id, package_id)`; the platform keys it.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-timeline` (MIT, Copyright (c)
//! 2026 Magolor; Copyright (c) 2026 DeepSeek) and kermanx/dsh-progress-check (MIT,
//! Copyright (c) 2026 kermanx). Notices: `extensions/rox.work-progress/NOTICE.md`.

mod events;
mod host;
mod impls;
mod periods;
mod report;
#[cfg(test)]
mod test;
mod tools;
mod tree;

pub use impls::*;
