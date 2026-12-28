#![deny(missing_docs)]
//! Outbound persistence adapters for the standalone Skills service.

#[cfg(feature = "postgres")]
pub mod pg_skills_repo;
#[cfg(feature = "postgres")]
pub mod shared_skills;
