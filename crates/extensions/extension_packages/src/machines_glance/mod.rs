//! Server module for `rox.machines-glance` (unifies beacon + machines-glance).
//!
//! Collects multi-host fleet telemetry snapshots and executes only strictly
//! allowlisted maintenance fix IDs. Arbitrary shell strings are always rejected.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
