//! Server module for `rox.ios-simulator` (device listing, UDID validation,
//! appearance/rotation controls, human takeover lock, and audit log).
//!
//! Uses a fail-closed [`IosSimulatorExecutor`] trait: when no macOS `roxd`
//! runner is attached, simulator commands return `executor_unavailable`.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
