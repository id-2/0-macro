//! Server module of `rox.ext.linear` (D17: Linear).
//!
//! Typed read-only access to Linear issues via Linear's official MCP server
//! (`remoteMcp` allowlist) with per-call consent verification so consent
//! revocation immediately cuts off already-open sessions.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-linear` (MIT, Copyright (c)
//! 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.linear/NOTICE`.

pub mod host;
mod impls;
pub mod previous;
pub mod service;
#[cfg(test)]
mod test;

pub use impls::*;
