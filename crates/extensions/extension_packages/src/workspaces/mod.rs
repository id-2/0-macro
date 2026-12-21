//! Server module for `rox.workspaces`.
//!
//! Lists multi-repo workspaces and plans or applies safe fast-forward-only syncs
//! that skip dirty, detached, or diverged checkouts.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
