//! Agent-facing surface of the extension platform (contract sections 9 and 11).
//!
//! - [`management`]: eight native tools that manage the caller's extension
//!   profile, registered once in `ai_tools`. Each is an adapter of one method of
//!   [`ports::ExtensionManagement`].
//! - [`package_tools`]: [`package_tools::ExtensionToolSet`], the tools of
//!   enabled packages as `ext__<package>__<tool>`, for the acting user's
//!   profile only. Every call asks [`ports::HostToolDecision`] first.
//! - [`events`]: the eight events a package may subscribe to in v0.1.
//!
//! Rules this module keeps:
//!
//! 1. Identity comes from the host. No tool argument names a user, a profile
//!    owner or a consent.
//! 2. Every caller built here is a program. A program never creates a consent;
//!    a widening plan answers `confirmation_required` until a person approves
//!    its digest in the app.
//! 3. No package id appears in this module. Routing reads registrations.
//! 4. Results carry ids, titles, versions, states and codes; never setting
//!    values, tokens, tool arguments or executable code. Manifest tool
//!    declarations and README text are untrusted documentation.

pub mod events;
pub mod management;
pub mod package_tools;
pub mod ports;

pub use management::{
    ExtensionAgentToolContext, MANAGEMENT_TOOLS, UnavailableExtensions, management_toolset,
};
pub use package_tools::{
    ExtensionToolSet, PACKAGE_TOOL_PREFIX, PackageToolSource, SessionToolScope, SessionToolScopes,
    WithPackageTools, is_package_tool, package_tool_name,
};
pub use ports::{Caller, CallerKind, ExtensionManagement, HostToolDecision};

#[cfg(test)]
mod test;
