//! Server module of `rox.provider-freehand`.
//!
//! Provides the fail-closed `freehand-acp` executor adapter contract,
//! ACP protocol/binary diagnostics, stream buffer bounding, and environment
//! sanitization.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
