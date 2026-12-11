//! Server module for `rox.agent-traces` (dossier B13, version 0.1.1).
//!
//! Provides the read-only `agent-traces` agent tool (`show`, `turns`, `compare`),
//! the `onTurnFinished` event handler (caching numeric totals and optionally
//! exporting scrubbed OTLP JSON when `auto-export` and `network.connect` are enabled),
//! and `delete_data` cleanup.
//!
//! Adapted from charpeni/bb-plugins `plugins/agent-traces` (MIT, Copyright (c)
//! 2026 Nicolas Charpentier) at commit 3857b64acb859ac7d4d3273a753af83d731ba1ce.
//! Notices: `extensions/rox.agent-traces/NOTICE`.

pub mod host;
mod impls;
pub mod otlp;
pub mod redact;
#[cfg(test)]
mod test;
pub mod trace;

pub use impls::*;
