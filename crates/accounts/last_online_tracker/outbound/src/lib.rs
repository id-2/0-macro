//! Part of `last_online_tracker`: the outbound adapters behind the core's ports: storage, queues and external clients.
//!
//! Outbound adapters for the last_online_tracker domain

pub mod redis;
pub mod time;

#[cfg(feature = "postgres")]
pub mod pg_team_seen_repo;
