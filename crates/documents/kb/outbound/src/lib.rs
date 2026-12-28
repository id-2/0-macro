#![deny(missing_docs)]
//! Knowledge Base (KB) outbound adapters: PostgreSQL repository, content-addressed
//! S3 blob store, the 1536-dim embedding adapter, the Smart Rule routine runner, and
//! the SSRF-guarded external source fetcher.

#[cfg(feature = "events")]
pub mod folder_events;
pub mod http_source_fetcher;
pub mod model_embedder;
#[cfg(feature = "postgres")]
pub mod pg_kb_repo;
#[cfg(feature = "routines")]
pub mod routine_runner;
#[cfg(feature = "s3")]
pub mod s3_blob_store;
