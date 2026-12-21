//! Server module for D25 `rox.im-bots` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-im-bundle` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`;
//! Satori payload mapping reference MIT © Shigma).
//! Provides isolated per-(bot, chat) messaging sessions using opaque `secrets.use`
//! references, durable per-(bot, event_id) deduplication surviving restarts,
//! owner-only default access rules, and idempotent outbound send receipts.

mod impls;
pub mod previous;
pub mod simulator;
#[cfg(test)]
mod test;

pub use impls::*;
