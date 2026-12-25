#![deny(missing_docs)]
//! Signed catalog of Rox extensions.
//!
//! The index lists which releases a profile may enable; the revocation list withdraws them. Both
//! are canonical JSON documents with detached Ed25519 envelopes. `release.json` records the
//! content hash and the deterministic archive of one bundled release, so CI can rebuild and
//! compare it.
//!
//! The curator CLI (`cargo x extensions`, feature `cli`) and the management service call the same
//! functions, so they cannot disagree about a release.

pub mod archive;
pub mod canonical;
pub mod digest;
pub mod error;
pub mod manifest_facts;
pub mod model;
pub mod publish;
pub mod queue;
pub mod release;
pub mod renewal;
pub mod signature;
pub mod verify;

#[cfg(feature = "cli")]
pub mod cli;

pub use error::{CatalogError, TrustFailure};

/// The one package the local `test-catalog` publishes and the service hands out as data.
pub const TEST_BUNDLE_ID: &str = "rox.test-bundle";

/// JSON Schemas generated from the Rust types, keyed by the file name under `extensions/schemas/`.
pub fn schemas() -> Vec<(&'static str, serde_json::Value)> {
    vec![
        (
            "index.schema.json",
            schemars::schema_for!(model::Index).to_value(),
        ),
        (
            "revocations.schema.json",
            schemars::schema_for!(model::RevocationList).to_value(),
        ),
        (
            "signature.schema.json",
            schemars::schema_for!(model::SignatureEnvelope).to_value(),
        ),
        (
            "trust-roots.schema.json",
            schemars::schema_for!(model::TrustRoots).to_value(),
        ),
        (
            "release.schema.json",
            schemars::schema_for!(model::ReleaseRecord).to_value(),
        ),
        (
            "listing.schema.json",
            schemars::schema_for!(model::PackageListing).to_value(),
        ),
    ]
}
