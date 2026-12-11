//! B12 `rox.workspace-editor` («Редактор рабочей копии») — server & `roxd` `files` adapter module.
//!
//! Adapted from `abdoutelb/bb-plugin-files-editor` (commit
//! `aa5b5f8fe26ac6ed373ca1e8e3651d7ace210e39`, MIT, Copyright (c) 2026 AbdElrahman Telb).
//! Provides workspace file tree, text/regex search, SHA-256 revision-checked saves
//! (producing explicit `Conflict` on concurrent external edits instead of silent overwrite),
//! and the read-only `workspace-files` agent tool.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
