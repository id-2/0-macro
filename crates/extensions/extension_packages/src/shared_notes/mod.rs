//! Server module of `rox.shared-notes` (B03, release 0.1.1).
//!
//! Block-addressed collaborative Markdown notes with independent proposals,
//! optimistic expectedVersion concurrency checks, multi-user concurrent accept,
//! and selective undo/redo without overwriting other users' accepted edits.
//!
//! Proposal state machine adapted from get-bb/bb plugins/docs (MIT,
//! Copyright (c) 2026 Michael Yong). Notice: `extensions/rox.shared-notes/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
