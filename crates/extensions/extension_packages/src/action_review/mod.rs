//! Server module of `rox.agent.action-review` (dossier D11).
//!
//! Advisory model risk evaluation before a tool call.
//!
//! SECURITY INVARIANT: The advisor can ONLY narrow a host `Run` verdict into
//! `Prompt` (ask the owner) or attach an advisory recommendation. It has NO
//! `AllowOverride` variant and can NEVER weaken `HostVerdict::Refuse` or
//! `HostVerdict::Prompt` — even when the reviewer model returns
//! `{"risk":"low","decision":"allow"}`.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-auto-review` (MIT, Copyright (c)
//! 2026 DeepSeek). Notices: `extensions/rox.agent.action-review/NOTICE`.

pub mod host;
mod impls;
pub mod policy;
#[cfg(test)]
mod test;

pub use impls::*;
