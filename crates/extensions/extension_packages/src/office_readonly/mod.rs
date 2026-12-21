//! Server module of `rox.office-readonly` (D23, current release 0.1.1).
//!
//! Validates DOCX, XLSX, and PPTX formats, computes SHA-256 source integrity
//! digests, guarantees read-only mode (`can_edit = false`, `sync_session = None`,
//! zero write paths), and routes unsupported platforms or renderer failures to
//! the configured fallback mode (`pdf` or `download`) without modifying source
//! files.
//!
//! Adapted from `@deepseek-ai/dsh-office-frame-forwarding-bundle` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.office-readonly/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
