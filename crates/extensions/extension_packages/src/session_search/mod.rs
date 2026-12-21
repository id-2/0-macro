//! Server module of `rox.session-search` (dossier D02).
//!
//! Searches earlier agent sessions strictly within the caller's host-resolved
//! ACL allowlist, builds ACL-filtered autocomplete suggestions, and reads a
//! matched message with a bounded neighbor window. Foreign and missing session
//! identifiers return the exact same `not_found` error so foreign sessions
//! cannot be enumerated or leaked in search hits or suggestions.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-experimental-session-search`
//! and `@deepseek-ai/dsh-tool-session-query` (MIT, Copyright (c) 2026 DeepSeek,
//! rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notices:
//! `extensions/rox.session-search/NOTICE`.

pub mod acl;
pub mod host;
mod impls;
pub mod query;
#[cfg(test)]
mod test;
pub mod tools;

pub use impls::*;
