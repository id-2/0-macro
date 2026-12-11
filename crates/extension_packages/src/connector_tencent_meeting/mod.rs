//! Server module for D30 `rox.connector.tencent-meeting` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-tencent-meeting` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Lists the day's meetings through `tmeet` (`provider-cli`) converted strictly to
//! the user's IANA time zone (computing the exact UTC window for the local calendar
//! day), and refuses any meeting modification (`meeting.update`) without explicit
//! permission (`allow_changes == true`) before launching any CLI process.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
