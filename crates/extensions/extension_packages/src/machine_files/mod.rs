//! B11 `rox.machine-files` («Файлы машины») — server & `roxd` `files` adapter module.
//!
//! Adapted from `xMinor-1/bb-plugins` (`plugins/file-manager`, commit
//! `4944f5f9737f20aeccd8e2bb1e6742ca046a3775`, MIT, Copyright (c) 2026 Foma).
//! Operates strictly inside an explicitly granted machine directory via
//! [`FilesConfinement`]; symlinks escaping the granted directory are refused
//! with `path_escape` and audited without recording file contents.

mod impls;
#[cfg(test)]
mod test;

#[cfg(test)]
use impls::STAGING_DIR;
pub use impls::*;
