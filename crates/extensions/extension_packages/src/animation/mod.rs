//! Server side of `rox.animation`: `.scene.json` validator and zero-CDN HTML exporter.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
