//! Unzips uploaded Word documents and asks for their PDF conversion.
//!
//! Production invokes [`handler::handler`] as a Lambda on S3 events. A
//! self-hosted stack has no Lambda and polls a queue instead ([`local_sqs`]).

#[allow(
    warnings,
    reason = "RMME after PR https://github.com/macro-inc/macro-api/pull/1816"
)]
pub mod config;
pub mod context;
pub mod handler;
pub mod local_sqs;
mod models;
mod service;
