//! Server module for D26 `rox.connector.feishu` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-feishu` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Runs strictly allow-listed `lark-cli` commands through `provider-cli`
//! (`CliExecutor`). NEVER auto-installs `lark-cli`: when missing, returns clear
//! diagnostics (`NotInstalled`, `error_cli_missing`) with zero process launches,
//! zero network calls, and zero files written.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
