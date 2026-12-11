#![deny(missing_docs)]
//! Outbound adapters for the event stream core's ports.

/// Entity accessors from `entity_access`.
pub mod entity_access;
/// Team membership from RoxDB.
pub mod pg_teams;
/// The `public-event-stream` flag.
pub mod preview_flag;
/// Concurrent-stream leases.
pub mod stream_limiter;
