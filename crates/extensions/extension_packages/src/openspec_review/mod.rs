//! Server module of `rox.openspec-review` (0.1.0).
//!
//! OpenSpec review threads with severity classification, unified diff patch
//! generation, explicit apply/dismiss/resolve/reopen state machine guarded by
//! optimistic `ifRevision`, and safe markdown export.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
