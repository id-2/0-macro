//! Server module for D24 `rox.computer-control` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-cua-bundle` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Rewritten around single-window user-picked leases, a strict 10-rule protected
//! surface denylist, immediate revocation with held-input release, and typed tool
//! actions (no `cua_run_code`).

pub mod adapter;
mod impls;
pub mod policy;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
