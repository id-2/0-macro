#![deny(missing_docs)]
//! Standalone Skills service inbound adapters (`/skills/v1` Axum HTTP router and `skills_*` MCP toolset).

pub mod axum_router;

#[cfg(feature = "ai_tools")]
pub mod toolset;
