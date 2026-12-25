//! Server module for `rox.shared-worktree`.
//!
//! Tracks join-code sharing state using redacted fingerprints only (raw tokens
//! never enter audit records), attributes peer file changes, detects overlaps,
//! and manages checkpoint rewinds.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
