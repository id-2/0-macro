//! Server module of `rox.ext.deepseek-chat-import` (D19: DeepSeek chat import).
//!
//! Imports DeepSeek website export ZIP archives (`export_format_version: 3`) into
//! a chosen Rox workspace with strict pre-inflation zip-slip & size guards,
//! SHA-256 content-hash deduplication, and cooperative cancellation on disable.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-deepseek-chat-import` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.deepseek-chat-import/NOTICE`.

pub mod archive;
pub mod conversation;
pub mod format;
pub mod host;
mod impls;
pub mod importer;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
