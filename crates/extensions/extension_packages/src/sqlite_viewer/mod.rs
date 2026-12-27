//! Server module of `rox.sqlite-viewer`.
//!
//! Provides strictly read-only SQL validation, bounded row and byte pagination,
//! schema inspection, SQLite magic header detection, and safe CSV/JSON export
//! helpers for bound SQLite database snapshots.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
