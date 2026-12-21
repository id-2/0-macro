//! Export the manifest's TypeScript types and JSON Schema for the SDK.
//!
//! Run with:
//!
//! ```text
//! cargo run -p extension_manifest --features cli --bin export_manifest_types
//! ```

use extension_manifest::{
    Capability, ContributionKind, ExtensionManifest, Problem, ProblemCode, manifest_schema,
    surface_catalog,
};
use specta::Types;
use specta_typescript::Typescript;
use std::fs;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let types = Types::default()
        .register::<ExtensionManifest>()
        .register::<Capability>()
        .register::<ContributionKind>()
        .register::<Problem>()
        .register::<ProblemCode>();
    let generated = Typescript::default().export(&types, specta_serde::PhasesFormat)?;
    let generated = generated
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    let schema = serde_json::to_string_pretty(&manifest_schema())?;
    let surfaces = serde_json::to_string_pretty(&surface_catalog())?;

    // The crate lives at `crates/extensions/extension_manifest`; the outputs are relative to the repository root.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for (output, content) in [
        (
            "packages/extension-sdk/src/generated/manifest.ts",
            generated,
        ),
        (
            "packages/extension-sdk/schema/rox-extension.schema.json",
            schema,
        ),
        (
            "packages/extension-sdk/src/generated/surfaces.json",
            surfaces,
        ),
    ] {
        let output = root.join(output);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(output, format!("{content}\n"))?;
    }
    Ok(())
}
