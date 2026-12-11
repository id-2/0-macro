//! D05 `rox.agent-terminals` («Терминалы агентов») — server & `roxd` `terminal` adapter module.
//!
//! Adapted from `deepseek-ai/deepseek-harness` (`packages/experimental/terminal-bundle`,
//! `terminal`, `tool-terminal`, commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT,
//! Copyright (c) 2026 DeepSeek).
//! Enforces strict `(profile_id, user_id, owner_agent_id)` fencing, subagent refusal,
//! explicit human Take control (making agent writes return `taken_over` while reads stay allowed),
//! Stop/signal, and lease-TTL/disable cleanup.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
