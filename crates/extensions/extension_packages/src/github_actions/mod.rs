//! Server module for `rox.github-actions`.
//!
//! Enforces HTTPS-only `api.github.com` transport with SSRF blocking and opaque
//! `SecretRef` validation. Production builds never open plaintext TCP sockets.

mod impls;
#[cfg(test)]
mod test;

pub use impls::*;
