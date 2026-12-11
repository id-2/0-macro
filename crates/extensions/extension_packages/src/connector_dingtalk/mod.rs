//! Server module for D28 `rox.connector.dingtalk` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-dingtalk` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Reads DingTalk work schedules through `dws` (`provider-cli`) using `--readonly`
//! status checks, strictly profile-scoped sign-out (`--profile <corp_id>:<user_id>`),
//! and a terminal `auth_denied` rule: authorization failure NEVER triggers retry,
//! write, or silent `auth login`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
