//! Server module of `rox.scheduled-send`.
//!
//! Scheduled message queue with strict future-timestamp validation,
//! periodic `dispatchDue` background task, and `toolSchedule` handler.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
