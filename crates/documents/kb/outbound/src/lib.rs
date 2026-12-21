#![deny(missing_docs)]
//! Knowledge Base (KB) outbound adapters: PostgreSQL repository and SSRF-guarded
//! external source fetcher.

pub mod http_source_fetcher;
#[cfg(feature = "postgres")]
pub mod pg_kb_repo;
