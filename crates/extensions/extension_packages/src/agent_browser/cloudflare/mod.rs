//! Browsers of Cloudflare Browser Run, driven over the Chrome DevTools
//! Protocol.
//!
//! Cloudflare keeps the list of sites itself (its "guardrails"), closes a
//! session after 20 minutes without a command, and serves the live screen.
//! Documentation: <https://developers.cloudflare.com/browser-run/>.

mod cdp;
mod login;
mod page;
mod runtime;
#[cfg(test)]
mod test;

pub use runtime::{CloudflareBrowsers, CloudflareConfig};
