//! Server module of `rox.promptsmith`.
//!
//! Deterministic prompt analyzer producing lint hints (vagueness, missing
//! acceptance criteria, ambiguous scope) and a tightened rewrite with a
//! unified diff.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
