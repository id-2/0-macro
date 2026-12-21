//! Server module of `rox.agent-browser` (B01, current release 0.1.1).
//!
//! Manages isolated browser sessions owned by an agent session, asks whoever
//! opened one where it may go before every step ([`access`]), hands the browser
//! to a person and back, and refuses at once when control is revoked by the
//! user. Browser runtimes implement [`port`].
//!
//! Adapted from `get-bb/bb` `plugins/browser-automation` (MIT, commit
//! `de268865a1507a54a0e82d00fd9f7da97aa0f4ae`). Notice: `extensions/rox.agent-browser/NOTICE`.

pub mod access;
mod impls;
pub mod port;
pub mod previous;
#[cfg(test)]
mod test;

pub use access::*;
pub use impls::*;
pub use port::*;
