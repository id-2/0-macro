//! Server module of `rox.connections.manager` (D15: Connections / Подключения).
//!
//! Manages connected apps and custom remote MCP servers on top of Rox's core
//! `mcp_servers` store: form validation (ported from DeepSeek Harness
//! `dsh-client-ui-connectors`, MIT), host allowlist & SSRF guard, connection
//! probing, tool invocation with immediate disable teardown, diagnostics, and
//! clean extension data deletion.

pub mod form;
pub mod host;
mod impls;
pub mod previous;
pub mod service;
#[cfg(test)]
mod test;

pub use impls::*;
