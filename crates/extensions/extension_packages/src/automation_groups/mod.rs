//! Server module of `rox.automation-groups`.
//!
//! Automation folder groups supporting create, rename, move, pause-all,
//! resume-all, and batch run triggers.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
