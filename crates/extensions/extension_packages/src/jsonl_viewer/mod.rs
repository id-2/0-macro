//! Server module of `rox.jsonl-viewer`.
//!
//! Parses real JSONL/NDJSON text into inferred typed schemas and column stats,
//! tracks malformed lines explicitly, validates read-only SELECT queries, and
//! enforces bounded row/byte pagination and CSV formula-injection escaping.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
