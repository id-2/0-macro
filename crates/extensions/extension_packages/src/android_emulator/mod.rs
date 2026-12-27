//! Server module for `rox.android-emulator` (AVD lifecycle, ADB nav controls,
//! strict physical-device serial refusal, and ADB action log).
//!
//! Only `emulator-*` serials are permitted. Physical USB and TCP device serials
//! are refused before reaching the executor. Uses a fail-closed
//! [`AndroidEmulatorExecutor`] trait returning `executor_unavailable` when no
//! `roxd` runner is attached.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
