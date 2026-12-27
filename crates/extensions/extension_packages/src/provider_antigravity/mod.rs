//! Server module of `rox.provider-antigravity`.
//!
//! Provides the fail-closed `antigravity-acp` executor adapter contract,
//! model/reasoning validation, quota window classification, and compaction/fork
//! status projection. Reuses constants and argument checks from
//! `crate::provider_cli` without mutating shared modules.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
