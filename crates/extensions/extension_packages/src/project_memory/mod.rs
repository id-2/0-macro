//! Server module of `rox.project-memory` (B05, adapted from bb `plugins/memory` MIT).
//!
//! Persistent project-scoped memory shared across all agents/providers in the
//! same project. Scope (`project_id`) is established exclusively by the host
//! caller context and can NEVER be overridden by tool arguments.

pub mod catalog;
mod impls;
pub mod previous;
pub mod safety;
pub mod store;
#[cfg(test)]
mod test;

pub use impls::*;
