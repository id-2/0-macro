#![deny(missing_docs)]
//! Evidence for an agent's result: what it started from, what it did, what
//! checked it and who approved it, recorded as it happens in a log that shows
//! when it was edited. Design: `docs/design/agent-result-evidence.md`.

pub mod card;
pub mod chain;
pub mod facts;
pub mod ports;
pub mod rules;
pub mod service;
