//! Server module of `rox.activity-board` (B14, adapted from bb `agent-board` MIT).
//!
//! Cross-project agent work board with runtime health, Needs Attention queue,
//! completion tracking, explicit staleness indication on source drop, and
//! duplicate-free reconciliation on reconnect.

pub mod engine;
mod impls;
pub mod model;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
