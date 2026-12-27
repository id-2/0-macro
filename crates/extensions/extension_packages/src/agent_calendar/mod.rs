//! Server module of `rox.agent-calendar`.
//!
//! Empty-safe agent activity timesheet aggregator grouped by day and project.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
