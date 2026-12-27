//! Server module of `rox.parquet-viewer`.
//!
//! Provides strictly read-only SQL validation (including file-scan function
//! blocking), PAR1 header/footer validation, bounded pagination, schema and
//! row-group metadata inspection, and CSV formula-injection neutralization.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
