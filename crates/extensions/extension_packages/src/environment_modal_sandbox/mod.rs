//! Server module of `rox.environment-modal-sandbox`.
//!
//! Manages Modal cloud sandbox lifecycle contracts (`create`, `start`, `stop`,
//! `snapshot`, `restore`, `destroy`) with fail-closed detached execution and
//! strict opaque `secret_ref:` validation (never accepts, stores, or echoes
//! raw API keys or tokens).

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
