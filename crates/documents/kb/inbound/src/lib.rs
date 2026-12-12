#![deny(missing_docs)]
//! Knowledge Base (KB) Phase 1 inbound adapters (Axum `/kb/v1` router and MCP `kb_*` toolset).

pub mod axum_router;

#[cfg(feature = "ai_tools")]
pub mod toolset;
