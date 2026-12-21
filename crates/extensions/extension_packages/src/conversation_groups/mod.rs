//! Server module of `rox.conversation-groups` (B08, release 0.1.1).
//!
//! Persists per-profile manual conversation order, custom groups, collapsed sections,
//! prunes deleted sessions on `session.closed`, and runs per-item permission-checked
//! bulk actions returning partial results (`done`, `refused`, `unchanged`).
//!
//! Inspired by yusuf8834/bb-sidebar (MIT). Notice: `extensions/rox.conversation-groups/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
