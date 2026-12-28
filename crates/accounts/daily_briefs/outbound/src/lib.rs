#![deny(missing_docs)]
//! Part of `daily_briefs`: the outbound adapters behind the core's ports: storage, queues and external clients.

#[cfg(feature = "postgres")]
pub mod pg_daily_briefs_repo;
