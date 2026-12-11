//! Server module of `rox.ext.conversation-titles` (dossier D20).
//!
//! Refreshes automatic conversation titles on topic change via `model.call` +
//! `sessions.rename`. Manually edited or explicitly pinned titles are strictly
//! preserved (0 model calls, 0 renames).
//!
//! Adapted from DeepSeek Harness
//! `@deepseek-ai/dsh-experimental-session-titles-bundle` and
//! `@deepseek-ai/dsh-session-title-all-prompts-llm` (MIT, Copyright (c) 2026
//! DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.ext.conversation-titles/NOTICE`.

pub mod host;
mod impls;
pub mod parse;
pub mod prompt;
pub mod retitle;
#[cfg(test)]
mod test;

pub use impls::*;
