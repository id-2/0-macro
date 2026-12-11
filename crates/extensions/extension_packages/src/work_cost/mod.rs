//! Server module of `rox.work-cost` (B18, adapted from `kalindudc/burn` MIT).
//!
//! Calculates step, session, and deduplicated child-task cost strictly from Rox
//! `ai_usage` and `ai_effective_pricing` records with tariff version, currency,
//! cached token split, and explicit unpriced flags (never invents rates).

pub mod family;
mod impls;
pub mod previous;
pub mod pricing;
pub mod report;
#[cfg(test)]
mod test;

pub use impls::*;
