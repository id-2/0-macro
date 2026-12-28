//! What a local RoxD installation consists of, without any I/O: the services
//! and what each one needs, the modules a person chooses, what has to start or
//! stop when the choice changes, the state each service is in, the addresses
//! under `rox.local`, and the `rox:///services/…` commands.
//!
//! Where an account's data lives and how it syncs is the storage mode, which
//! the desktop app records for each account (`docs/design/roxd-modes.md`).
//! These services belong to the computer: nothing here reads or changes a mode,
//! and a stopped service is reported as such, never replaced by the cloud.
#![deny(missing_docs)]

pub mod bundle;
pub mod catalog;
pub mod choice;
pub mod gateway;
pub mod plan;
pub mod ports;
pub mod service;
pub mod status;
pub mod uri;
