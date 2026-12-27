#![deny(missing_docs)]
//! Bot management hex crate.
//!
//! Domain layer for bots.

/// What a personal bot may do without its owner.
pub mod action_modes;
/// The agents a person may assign to a task or project.
pub mod assignee_agents;
/// Where a personal bot's browser may go, and its logins.
pub mod browser_access;
/// The browsers a personal bot has open, as its owner sees and controls them.
pub mod browser_screens;
/// The personal bot every user starts with.
pub mod default_bot;
/// Bot lifecycle event contracts.
pub mod events;
/// Pausing and deleting a personal bot.
pub mod lifecycle;
/// Bot domain models.
pub mod models;
/// What a personal bot's profile shows beside the agent itself.
pub mod personal_settings;
/// Bot ports.
pub mod ports;
/// Pushes changed bot profiles to the people who see them.
pub mod profile_fanout;
/// Changes to a personal bot that wait for its owner.
pub mod proposals;
/// Bot service.
pub mod service;
/// Token utilities.
#[cfg(any(test, feature = "test-utils"))]
#[doc(hidden)]
pub mod testing;
pub mod tokens;
