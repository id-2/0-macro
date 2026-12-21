#![deny(missing_docs)]
//! Part of `bots`: the outbound adapters behind the core's ports: storage, queues and external clients.
//!
//! Outbound adapters for bots.

/// Postgres store of action modes, and what they need from other domains.
pub mod action_modes;
#[cfg(feature = "realtime")]
/// Connection-gateway publisher for changed bot profiles.
pub mod connection_gateway_profiles;
/// Postgres bot repository.
pub mod pg_bots_repo;
