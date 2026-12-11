//! Server module of `rox.github-agent` (B04, adapted from bb `plugins/github` MIT).
//!
//! Enforces an explicit per-profile allowlist (`allowed-repos`) BEFORE any
//! GitHub REST call, supports picking issues/PRs and extracting a selected diff
//! fragment for agent sessions, and immediately purges search & cache rows when
//! a repository is revoked or `delete_data` is called.

pub mod diff;
pub mod http;
mod impls;
pub mod previous;
pub mod store;
#[cfg(test)]
mod test;

pub use impls::*;
