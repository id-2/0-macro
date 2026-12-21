#![deny(missing_docs)]
//! Standalone Skills registry domain models, starter catalog, ports, and service orchestration.

pub mod models;
pub mod ports;
pub mod service;
pub mod starter_catalog;
#[cfg(any(test, feature = "test-utils"))]
pub mod testing;
