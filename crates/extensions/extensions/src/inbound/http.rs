//! Management HTTP API of the extension platform, mounted by the host under `/extensions`.
//!
//! Human sessions only. Profile access is decided here from two port answers (profile owner and
//! team role); every product rule (plans, consent, grants, phases) stays behind the ports.

/// Deny-by-default profile access rules shared by every profile-scoped route.
mod access;
/// Curator draft queue endpoints for external verified indexes (v0.2, D16).
pub mod curator_queue;
/// `/dictation/transcribe` HTTP route stub and adapter (v0.2, D21).
pub mod dictation;
/// Wire types shared with the generated web client.
pub mod model;
/// Service ports the router calls; implemented by the lifecycle and authority modules.
pub mod ports;
/// Route table, handlers, CSRF and `no-store` response policy.
pub mod router;
