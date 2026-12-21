//! Server module of `rox.side-chat` (dossier D03).
//!
//! Implements `/side` branching from a chosen (or latest completed) message of a
//! conversation/session into an independent side branch beside the main dialog.
//! The main conversation is never modified; the child records a backlink to
//! `(source_id, branch_message_id)`.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-client-ui-sidechat` (MIT,
//! Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Notices: `extensions/rox.side-chat/NOTICE`.

pub mod fork;
pub mod host;
mod impls;
pub mod projection;
#[cfg(test)]
mod test;
pub mod title;

pub use impls::*;
