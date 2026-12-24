//! Server module of `rox.postgres-viewer`.
//!
//! Detects PGDMP custom archive vs plain-text SQL dumps, extracts read-only
//! CREATE TABLE schemas without executing DDL, enforces strict read-only SQL
//! validation (blocking COPY, psql meta-commands, dollar-quoting, and server-file
//! functions), and provides bounded pagination and CSV escaping.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
