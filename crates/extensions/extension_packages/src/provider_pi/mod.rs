//! Server module of `rox.provider-pi`.
//!
//! Provides the fail-closed `pi-acp` executor adapter contract, message-edit
//! revision records, compaction strategy validation, and environment
//! sanitization.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
