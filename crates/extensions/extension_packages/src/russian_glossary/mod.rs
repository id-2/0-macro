//! Server module of `rox.russian-glossary` (B17, release 0.1.1).
//!
//! Pure local glossary lookup for third-party extension descriptions, commands,
//! and hints. Never makes network calls, never accepts logs, field values,
//! chat messages, or code blocks (`NOT_ELIGIBLE`).
//!
//! Policy semantics adapted from g94590/bb-plugin-russian (MIT,
//! Copyright (c) 2026 Vitalli Fotich). Notice: `extensions/rox.russian-glossary/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
