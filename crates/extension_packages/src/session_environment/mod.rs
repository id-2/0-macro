//! Server module of `rox.session-environment` (D04, current release 0.1.1).
//!
//! Implements the `ssh-env` executor adapter: picks an explicitly allowlisted
//! SSH host alias and remote working directory, verifies pinned SHA256 host
//! keys, binds a revocable SSH lease to an agent session, and routes remote
//! reads and shell commands exclusively to the chosen SSH host.
//!
//! CRITICAL INVARIANT: On disconnect or lease revocation, every remote call
//! MUST fail cleanly with `environment_unavailable` / `permission_revoked` and
//! MUST NEVER silently fall back to local execution.
//!
//! Adapted from `@deepseek-ai/dsh-client-ui-environment` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.session-environment/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
