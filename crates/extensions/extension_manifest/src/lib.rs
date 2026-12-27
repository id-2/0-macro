//! The manifest of a Rox extension release, `rox-extension.json`, and its
//! validation. [`ExtensionManifest`] is the source of truth: decoding into it
//! is the first check, the JSON Schema comes from it through schemars, and the
//! SDK's TypeScript through specta. Every check returns [`Problem`]s with a
//! stable [`ProblemCode`]; no check reads a database or the network.

mod bot_template;
mod capability;
mod catalog;
mod contribution;
mod decode;
mod ids;
mod manifest;
mod problem;
mod surface;
mod validate;
mod version;

pub use bot_template::*;
pub use capability::*;
pub use catalog::*;
pub use contribution::*;
pub use decode::{MAX_MANIFEST_BYTES, decode_manifest, decode_manifest_bytes};
pub use ids::*;
pub use manifest::*;
pub use problem::{Problem, ProblemCode};
pub use surface::*;
pub use validate::*;
pub use version::*;

/// The file name of a manifest in a package directory.
pub const MANIFEST_FILE: &str = "rox-extension.json";

/// The JSON Schema of `rox-extension.json`, for editors, the catalog and the
/// generated `manifest.schema.json`. The schema is a subset of the rules:
/// [`decode_manifest`] also checks what a schema cannot say.
pub fn manifest_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(ExtensionManifest))
        .expect("a generated schema serializes")
}

#[cfg(test)]
mod test;
