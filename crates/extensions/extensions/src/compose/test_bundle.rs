//! The one package whose web code the server hands out as data: `rox.test-bundle`.
//!
//! Every other package runs code built into the app. This one exists to exercise the
//! install, enable, use and remove path with a package the build does not contain, so it loads
//! only from a catalog signed in the [`TrustDomain::Test`] domain, which the service accepts in
//! the local environment alone. The bytes are checked against the content hash the signed index
//! holds before anything is served.
//!
//! [`TrustDomain::Test`]: extension_catalog::model::TrustDomain::Test

use std::path::Path;

use extension_catalog::canonical::from_json;
use extension_catalog::digest::{ContentHash, FileEntry, Sha256Hex};
use extension_catalog::model::ReleaseRecord;
use extension_manifest::{ExtensionManifest, decode_manifest};

use super::BundledRelease;
use super::catalog_loader::{CatalogLoadError, read_bytes};
use crate::domain::models::{Admission, PackageId, Version};

/// The only package id this module serves.
pub const TEST_BUNDLE_ID: &str = "rox.test-bundle";
const MANIFEST_FILE: &str = "rox-extension.json";
const WORKER_FILE: &str = "worker.js";
/// Largest worker the server hands out.
const MAX_WORKER_BYTES: usize = 64 * 1024;

/// A verified manifest and the worker source that runs it.
#[derive(Debug, Clone, PartialEq)]
pub struct TestBundle {
    /// Always [`TEST_BUNDLE_ID`].
    pub package_id: PackageId,
    /// Release the signed index pins.
    pub version: Version,
    /// The manifest as published.
    pub manifest: serde_json::Value,
    /// JavaScript of the worker.
    pub worker_source: String,
    /// SHA-256 of `worker_source`.
    pub worker_sha256: String,
}

/// Reads `<dir>/rox.test-bundle` when `releases`, taken from a test-signed index, admit it.
///
/// # Errors
///
/// Returns [`CatalogLoadError::TestBundleInvalid`] when the files differ from the signed content
/// hash or the manifest asks for more than one worker with commands can do.
pub(super) fn load(
    dir: &Path,
    releases: &[BundledRelease],
) -> Result<Option<TestBundle>, CatalogLoadError> {
    let Some(release) = releases.iter().find(|release| {
        release.current
            && release.facts.package_id.as_str() == TEST_BUNDLE_ID
            && release.facts.admission == Admission::Allowed
    }) else {
        return Ok(None);
    };
    let invalid = |reason: &str| CatalogLoadError::TestBundleInvalid(reason.to_owned());
    let package_dir = dir.join(TEST_BUNDLE_ID);

    let record: ReleaseRecord = from_json(
        &read_bytes(&package_dir.join("release.json"))?,
        "release.json",
    )?;
    let version = release.facts.version.to_string();
    if record.id != TEST_BUNDLE_ID || record.version != version {
        return Err(invalid("release.json describes another release"));
    }
    if ContentHash::of_files(&record.files).to_string() != release.facts.content_hash {
        return Err(invalid("release.json differs from the signed content hash"));
    }
    let [manifest_entry, worker_entry] = record.files.as_slice() else {
        return Err(invalid("a test bundle is one manifest and one worker"));
    };
    let manifest_bytes = checked_file(&package_dir, manifest_entry, MANIFEST_FILE)?;
    let worker_bytes = checked_file(&package_dir, worker_entry, WORKER_FILE)?;
    if worker_bytes.len() > MAX_WORKER_BYTES {
        return Err(invalid("the worker is too large"));
    }

    let manifest: serde_json::Value =
        serde_json::from_slice(&manifest_bytes).map_err(|_| invalid("the manifest is not JSON"))?;
    let decoded =
        decode_manifest(&manifest).map_err(|_| invalid("the manifest does not decode"))?;
    if decoded.id.as_str() != TEST_BUNDLE_ID || decoded.version.to_string() != version {
        return Err(invalid("the manifest describes another release"));
    }
    if !only_worker_commands(&manifest, &decoded) {
        return Err(invalid("a test bundle has web commands only"));
    }

    Ok(Some(TestBundle {
        package_id: release.facts.package_id.clone(),
        version: release.facts.version.clone(),
        manifest,
        worker_sha256: Sha256Hex::digest(&worker_bytes).to_string(),
        worker_source: String::from_utf8(worker_bytes)
            .map_err(|_| invalid("the worker is not UTF-8"))?,
    }))
}

fn checked_file(
    package_dir: &Path,
    entry: &FileEntry,
    name: &str,
) -> Result<Vec<u8>, CatalogLoadError> {
    let bytes = read_bytes(&package_dir.join(name))?;
    if entry.path != format!("web/{name}") || entry.sha256 != Sha256Hex::digest(&bytes) {
        return Err(CatalogLoadError::TestBundleInvalid(format!(
            "{name} differs from the signed release"
        )));
    }
    Ok(bytes)
}

fn only_worker_commands(raw: &serde_json::Value, manifest: &ExtensionManifest) -> bool {
    let kinds = raw["contributions"].as_array();
    raw["execution"]["web"] == true
        && raw["execution"]["server"] == false
        && manifest.bot_template.is_none()
        && manifest.parts.is_empty()
        && kinds.is_some_and(|rows| {
            !rows.is_empty()
                && rows
                    .iter()
                    .all(|contribution| contribution["kind"] == "command")
        })
}
