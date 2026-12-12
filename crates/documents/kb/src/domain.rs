//! Domain models, text extraction, port traits, and domain service.

pub mod extractor;
pub mod models;
#[cfg(feature = "ports")]
pub mod ports;
#[cfg(feature = "ports")]
pub mod service;
