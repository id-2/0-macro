#![deny(missing_docs)]
//! Knowledge Base (KB) Phase 1 crate: Universal Inbox, full-text + vector
//! search with explicit `rank`, Smart Groups, tagging, `@links`, and
//! `See Also` recommendations.
//!
//! # Architecture
//!
//! - **domain**: models, text extraction, ports, and domain service.
//! - **inbound**: Axum `/kb/v1` router and MCP `kb_*` toolset.
//! - **outbound**: PostgreSQL repository (`kb_databases`, `kb_group_meta`, `kb_record_meta`).

pub mod domain;

#[cfg(any(feature = "inbound", feature = "ai_tools"))]
pub mod inbound;

#[cfg(feature = "outbound")]
pub mod outbound;
