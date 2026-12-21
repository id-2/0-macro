//! Server module for `rox.branch-graph`.
//!
//! Provides deterministic commit DAG lane layout with explicit cycle handling
//! and bounded commit inspection.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
