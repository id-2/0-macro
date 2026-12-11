//! Server module of `rox.agent.session-resume` (dossier D12).
//!
//! Listens to `session.turn-interrupted`, recovers interrupted turns after a
//! restart ONCE automatically (idempotent by `(sessionId, turnActionId)`), and
//! on any second failure requires explicit manual confirmation (`awaiting-decision`)
//! so an infinite restart/resume loop can never occur.
//!
//! Adapted from `@deepseek-ai/dsh-session-auto-resume` (MIT, Copyright (c)
//! 2026 DeepSeek). Notices: `extensions/rox.agent.session-resume/NOTICE`.

pub mod host;
mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
