//! Server side of `rox.references`: HTTPS-only visual moodboard tools.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
