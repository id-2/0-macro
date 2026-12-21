//! Server module of `rox.provider-limits` (B10, current release 0.1.1).
//!
//! Tracks per-provider quota remaining, reading source, and reset time. Uses
//! `secrets.use` exclusively as an opaque `SecretRef` injected by the trusted
//! host HTTP adapter — raw secret values never enter module memory, logs, or
//! storage. Preserves distinct provider readings side-by-side (never averaged)
//! and represents absent readings as `Unknown` + last update time.
//!
//! Adapted from `MateoCerquetella/bb-plugins` `plugins/usage-tracker` (MIT,
//! commit `8a64e1361f77eaf172f6f24376d714f428451d96`). Notice: `extensions/rox.provider-limits/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
