#![deny(missing_docs)]
//! Part of `skills`: the outbound adapters behind the core's ports: storage, queues and external clients.
//!
//! Outbound adapters for skill functionality.

pub mod document_skill_reader;
pub mod pg_bot_skill_sets;
pub mod search_service_searcher;
pub mod soup_skill_lister;
