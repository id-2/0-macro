//! Type-checking a program without running it.

use crate::{Diagnostic, SourceFile};
use std::collections::BTreeSet;

/// The SDK, as a check request's `imports` names it.
pub const SDK_IMPORT: &str = "@rox-one/sdk";
/// The SDK without the methods that spend its caller's AI allowance: a
/// program importing [`SDK_IMPORT`] checks against those declarations. One
/// that checks with the SDK and not with this uses a paid method.
pub const FREE_SDK_IMPORT: &str = "@rox-one/sdk#free";

/// Modules to type-check together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRequest {
    /// The program's modules; one may use the types another exports.
    pub files: Vec<SourceFile>,
    /// A module whose `declare global` types the files may use without
    /// importing them, such as the type of `main`'s argument.
    pub declarations: String,
    /// Bare module names the files may import besides each other
    /// (`@rox-one/sdk`, `handlebars`).
    pub imports: BTreeSet<String>,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReport {
    /// The type checker's problems; empty when the files check.
    pub diagnostics: Vec<Diagnostic>,
    /// The fingerprint of the declarations actually checked against.
    pub fingerprint: String,
}
