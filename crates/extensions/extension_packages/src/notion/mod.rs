//! Server module of `rox.ext.notion` (D18: Notion).
//!
//! Live-reads blocks of user-attached Notion pages via Notion's official MCP
//! server (`remoteMcp` allowlist). Out-of-scope documents are neither found nor
//! cached in extension storage, search index, or cache.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-notion` (MIT, Copyright (c)
//! 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.notion/NOTICE`.

pub mod host;
mod impls;
pub mod previous;
pub mod service;
#[cfg(test)]
mod test;

pub use impls::*;
