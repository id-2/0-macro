//! Inbound driving adapters for Knowledge Base (Axum HTTP router and MCP tools).

#[cfg(feature = "inbound")]
pub mod axum_router;
#[cfg(feature = "ai_tools")]
pub mod toolset;
