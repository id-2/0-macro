//! Server module of `rox.external-taskboard` (B19, adapted from `bb-plugin-taskboard` MIT).
//!
//! Real HTTP adapters for all 5 external trackers (GitHub, GitLab, Gitea,
//! Linear, Jira Cloud) without spawning CLI binaries (`gh`/`glab`/`gt`), with
//! pagination, loop/rate-limit/auth/host guards, list & kanban board grouping,
//! sync state tracking, and atomic cache purge on account switch.

pub mod adapters;
pub mod http;
mod impls;
pub mod model;
pub mod previous;
pub mod store;
#[cfg(test)]
mod test;

pub use impls::*;
