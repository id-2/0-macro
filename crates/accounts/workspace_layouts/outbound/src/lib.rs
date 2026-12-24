#![deny(missing_docs)]
//! Part of `workspace_layouts`: the outbound adapters behind the core's ports: storage, queues and external clients.

#[cfg(feature = "postgres")]
pub mod pg_workspace_layouts_repo;
