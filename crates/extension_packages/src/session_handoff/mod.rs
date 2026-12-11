//! Server module of `rox.session-handoff` (B15, adapted from bb `handoff` MIT).
//!
//! Transfers a selected turn range to another agent/provider or machine with
//! explicit user confirmation, full provenance linking back to the original
//! session, deterministic idempotency (zero duplicate sessions on replay or
//! lost response), and strict exclusion of credentials and unauthorized files.

pub mod document;
mod impls;
pub mod previous;
pub mod scrub;
#[cfg(test)]
mod test;

pub use impls::*;
