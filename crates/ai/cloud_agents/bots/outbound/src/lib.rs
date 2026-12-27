#![deny(missing_docs)]
//! Part of `bots`: the outbound adapters behind the core's ports: storage, queues and external clients.
//!
//! Outbound adapters for bots.

/// Postgres store of action modes, and what they need from other domains.
pub mod action_modes;
/// Changes to a bot's skills and routines that its owner approved.
pub mod approved_changes;
/// Postgres store of the sites and logins of bots' browsers.
pub mod browser_access;
/// Encryption of the logins of bots' browsers.
pub mod browser_access_kms;
/// Postgres store of the browsers bots have open and what they ask in them.
pub mod browser_sessions;
#[cfg(feature = "realtime")]
/// Connection-gateway publisher for changed bot profiles.
pub mod connection_gateway_profiles;
/// Which language an owner is written to in.
pub mod owner_language;
/// What a personal bot's profile shows, for the tools that read it.
pub mod personal_settings;
/// Postgres bot repository.
pub mod pg_bots_repo;
/// Holding and deleting the routines of paused and deleted bots.
pub mod routine_holds;
