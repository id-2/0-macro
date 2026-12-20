#![deny(missing_docs)]
//! Knowledge Base (KB) outbound adapters: PostgreSQL repository and OpenAI-compatible
//! HTTP 1536-dim embeddings client.

pub mod http_embedder;
#[cfg(feature = "postgres")]
pub mod pg_kb_repo;
