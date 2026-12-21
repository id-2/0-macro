//! Server module of `rox.ext-catalog-sources` (D16, Wave-1 label `rox.ext.catalog-sources`, release 0.1.1).
//!
//! Imports verified external extension indexes ONLY into the curator drafts
//! queue. Performs cryptographic Ed25519 detached signature verification over
//! raw index bytes against a pinned public key before parsing or staging any
//! draft. Cannot auto-publish, cannot install packages, and disabling this
//! module leaves the main Rox Marketplace storefront intact.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-plugin-market-bundle` (MIT,
//! commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.ext-catalog-sources/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
