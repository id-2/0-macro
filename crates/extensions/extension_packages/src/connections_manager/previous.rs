//! Previous release (`0.1.0`) compatibility metadata for `rox.connections.manager`.

/// Previous bundled release version (for update/rollback verification).
pub const VERSION: &str = "0.1.0";

/// Server handlers exported by `0.1.0`.
pub const HANDLERS: &[&str] = &["toolProbeServer", "toolInvokeTool", "onSessionClosed"];
