//! Server module of `rox.agent-browser` (B01, current release 0.1.1).
//!
//! Manages isolated browser sessions owned by an agent session, enforces host
//! allowlists, serializes actions per session, streams JPEG preview frames,
//! and enforces immediate refusal when control is revoked by the user.
//!
//! Adapted from `get-bb/bb` `plugins/browser-automation` (MIT, commit
//! `de268865a1507a54a0e82d00fd9f7da97aa0f4ae`). Notice: `extensions/rox.agent-browser/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
