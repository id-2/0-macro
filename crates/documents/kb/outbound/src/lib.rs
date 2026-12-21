#![deny(missing_docs)]
//! Knowledge Base (KB) outbound adapters: PostgreSQL repository, content-addressed
//! S3 blob store, and the 1536-dim embedding adapter.

pub mod model_embedder;
#[cfg(feature = "postgres")]
pub mod pg_kb_repo;
#[cfg(feature = "s3")]
pub mod s3_blob_store;
