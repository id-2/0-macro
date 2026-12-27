#![deny(missing_docs)]
//! Support desk: one support conversation per workspace, seen from two sides.
//!
//! Every workspace has at most one support channel, an ordinary team channel
//! that all its members join. The support user (one shared account) is its
//! owner, so members see replies from support and nobody else. The channel is
//! linked to the workspace by `team.id`, never by name.
//!
//! Operators are the people behind the support user. They are not members of
//! the channel: they read and answer it through this domain, which acts as the
//! support user in that one channel. An operator therefore gains no access to
//! any other data of the workspace, and members never see who answered. Which
//! operator wrote a reply is recorded for audit only.
//!
//! Domain layer: models, ports and the service.

pub mod models;
pub mod ports;
pub mod service;
