#![deny(missing_docs)]
//! Part of `team_usage`: the outbound adapters behind the core's ports: storage, queues and external clients.

#[cfg(feature = "postgres")]
pub mod pg_team_usage_repo;
