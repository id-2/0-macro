#![deny(missing_docs)]
//! Part of `bots`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core.
//!
//! Inbound HTTP and AI-tool adapters for bots.

/// Axum router for what a personal bot may do without its owner.
pub mod action_modes;
/// Axum router for bot management.
pub mod axum_router;
/// Axum router for the sites and logins of a personal bot's browser.
pub mod browser_access;
/// Axum router for the browsers a personal bot has open.
pub mod browser_screens;
/// Axum router for channel-scoped bot webhooks.
pub mod channel_webhook_router;
#[cfg(feature = "realtime")]
/// Kafka consumer pushing changed bot profiles to web clients.
pub mod profile_consumer;
#[cfg(feature = "ai_tools")]
/// AI tools for managing bots.
pub mod toolset;
