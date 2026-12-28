#![deny(missing_docs)]
//! Part of `home_layouts`: the inbound adapters: HTTP routes, AI tools, workers and listeners that drive the core.

pub mod axum_router;

#[cfg(feature = "toolset")]
pub mod toolset;

pub mod widgets_router;
