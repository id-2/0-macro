//! Server module of `rox.connector.tencent-docs` (D29: Tencent Docs).
//!
//! Connects to Tencent Docs' official hosted MCP server through Rox's MCP client
//! with a strict manifest `remoteMcp` allowlist and default `read-only` mode that
//! blocks any write or unclassified tool BEFORE any API call leaves Rox.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-tencent-docs` (MIT, Copyright
//! (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.connector.tencent-docs/NOTICE`.

pub mod host;
mod impls;
pub mod policy;
pub mod previous;
pub mod service;
#[cfg(test)]
mod test;

pub use impls::*;
