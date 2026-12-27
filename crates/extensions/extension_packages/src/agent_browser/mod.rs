//! Server module of `rox.agent-browser` (B01, current release 0.1.1).
//!
//! Manages isolated browser sessions owned by an agent session, asks whoever
//! opened one where it may go before every step ([`access`]), hands the browser
//! to a person and back ([`takeover`]), and refuses at once when control is
//! revoked by the user. Browser runtimes implement [`port`]; [`cloudflare`] is
//! the one there is.
//!
//! Adapted from `get-bb/bb` `plugins/browser-automation` (MIT, commit
//! `de268865a1507a54a0e82d00fd9f7da97aa0f4ae`). Notice: `extensions/rox.agent-browser/NOTICE`.

pub mod access;
pub mod cloudflare;
mod hosted;
mod impls;
pub mod port;
pub mod previous;
mod record;
pub mod takeover;
#[cfg(test)]
mod test;
mod tools;
mod view;

pub use access::*;
pub use cloudflare::{CloudflareBrowsers, CloudflareConfig};
pub use hosted::HostedBrowser;
pub use impls::*;
pub use port::*;
pub use record::{BrowserSessionRecord, ControlState, HARD_LIMIT_SECS, SessionState};
pub use takeover::*;
pub use tools::{BrowserTool, tools};
pub use view::{BrowserSessionView, TakeoverView, ViewState};
