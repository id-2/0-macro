//! Server module for D27 `rox.connector.wecom` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-wecom` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Searches the corporate directory via `wecom-cli` (`provider-cli`), strips internal
//! vendor IDs from returned contacts, and adds a durable host-side revocation mark on
//! disconnect because `wecom-cli` lacks a revoke command: after disconnect, data and
//! commands become unavailable immediately with zero CLI launches.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
