#![deny(missing_docs)]
//! Part of `home_layouts`: the outbound adapters behind the core's ports: storage, queues and external clients.

#[cfg(feature = "postgres")]
pub mod pg_home_layouts_repo;

#[cfg(feature = "postgres")]
pub mod pg_home_widgets_repo;
