//! Clean-room server module of `rox.specialists` (B16, release 0.1.1).
//!
//! Independent implementation authored from scratch for Rox under AGPL-3.0-only.
//! Zero upstream code, text, or assets from `tobi/bb-bots-sidebar`.
//!
//! Enforces strict per-specialist isolation:
//! - Personal memory (<= 3,000 chars) and instructions (<= 4,096 chars) per specialist.
//! - At most one owner specialist per project (`PROJECT_ALREADY_OWNED`).
//! - At most one specialist per session; host resolves specialist identity solely
//!   from `caller_session_id` and ignores any foreign id in arguments.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
