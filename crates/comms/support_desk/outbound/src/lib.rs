#![deny(missing_docs)]
//! Driven adapters of the support desk.

#[cfg(feature = "postgres")]
pub mod pg_support_repo;
pub mod presence;
