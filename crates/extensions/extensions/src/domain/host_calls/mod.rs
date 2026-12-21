//! Typed v0.2 host-call adapters (zero per-package hardcoding).
//!
//! Every adapter authorizes each call through [`crate::domain::authority::decide::Broker::decide`]
//! against a concrete [`crate::domain::authority::capability::Target`] before touching any core port.

/// Outbound HTTPS egress adapter (`network.connect`) with host allowlist and SSRF guards.
pub mod network;
/// Session host-call adapters (`sessions.fork`, `sessions.import`, `sessions.rename`, `sessions.share`).
pub mod sessions;
/// Workspace host-call adapters (`documents.*`, `memory.*`, `attachments.read`, `runtimes.status`, `connections.manage`).
pub mod workspace;
