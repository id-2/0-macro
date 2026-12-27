//! Server module for `rox.xcode` (Xcode builds, status, and xcresult diagnostics).
//!
//! Uses a fail-closed [`XcodeExecutor`] trait: when no macOS `roxd` runner is
//! attached, build actions return `executor_unavailable` instead of fabricating
//! a passing build.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
