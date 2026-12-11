//! Verified catalog loader for [`BuiltinCatalog`] from a repository `extensions/` directory.
//!
//! Reads and cryptographically verifies `index/index.json` + `index/index.json.sig` (and
//! `index/revocations.json` + `index/revocations.json.sig` when present) using `extension_catalog`
//! with zero external network calls.
//!
//! - In production (`allow_test_domain = false`), only [`TrustDomain::Production`] keys from
//!   `trust/roots.json` (or an explicit `trust_roots_file`) are accepted, and `rox.control-package`
//!   is never loaded.
//! - In local development (`allow_test_domain = true`), `trust/test-trust-root.json` and
//!   [`TrustDomain::Test`] are accepted, and `include_control` may optionally add
//!   `rox.control-package` without leaking it into the default 50-package catalog.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use extension_catalog::CatalogError;
use extension_catalog::canonical::from_json;
use extension_catalog::digest::Sha256Hex;
use extension_catalog::model::{
    Index, ReleaseEntry, ReleaseState, RevocationList, RevocationReason, SignatureEnvelope,
    TrustDomain, TrustRoot, TrustRoots,
};
use extension_catalog::signature::TrustAnchor;
use extension_catalog::verify::{VerifyContext, verify_signed_index, verify_signed_revocations};
use serde::Deserialize;

use super::{BuiltinCatalog, BundledRelease, PackageCatalogMeta};
use crate::domain::models::{Admission, PackageId, ReleaseFacts, Version};

/// Options controlling how [`BuiltinCatalog::from_repo_extensions_dir`] verifies and loads releases.
#[derive(Debug, Clone, Default)]
pub struct CatalogLoadOptions {
    /// Accept [`TrustDomain::Test`] and `trust/test-trust-root.json` (local/test environments only).
    pub allow_test_domain: bool,
    /// Optionally append `rox.control-package` from `<dir>/rox.control-package/rox-extension.json`.
    /// Ignored unless `allow_test_domain` is also `true`.
    pub include_control: bool,
    /// Explicit trust roots file overriding `<dir>/trust/{roots,test-trust-root}.json`.
    pub trust_roots_file: Option<PathBuf>,
}

/// Failure while reading or cryptographically verifying a local extensions catalog directory.
#[derive(Debug, thiserror::Error)]
pub enum CatalogLoadError {
    /// File system read error.
    #[error("failed to read catalog file {path}: {source}")]
    Io {
        /// Path that failed to read.
        path: PathBuf,
        /// Underlying OS error.
        source: std::io::Error,
    },
    /// Cryptographic, schema, chain, or expiry failure from `extension_catalog`.
    #[error("catalog verification failed: {0}")]
    Catalog(#[from] CatalogError),
    /// No trust roots were found for the active trust domain policy.
    #[error("no catalog trust roots found in {0}")]
    MissingTrustRoots(PathBuf),
    /// Verified index carried a package id rejected by the lifecycle parser.
    #[error("invalid package id in verified catalog: {0}")]
    InvalidPackageId(String),
    /// Verified index carried a release version rejected by the lifecycle parser.
    #[error("invalid version in verified catalog: {0}")]
    InvalidVersion(String),
    /// `rox.control-package/rox-extension.json` could not be parsed.
    #[error("invalid control package manifest {path}: {reason}")]
    ControlPackageInvalid {
        /// Manifest path.
        path: PathBuf,
        /// Reason string.
        reason: String,
    },
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, CatalogLoadError> {
    std::fs::read(path).map_err(|source| CatalogLoadError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn load_trust_anchors(
    dir: &Path,
    options: &CatalogLoadOptions,
) -> Result<Vec<TrustAnchor>, CatalogLoadError> {
    if let Some(path) = &options.trust_roots_file {
        let bytes = read_bytes(path)?;
        return if options.allow_test_domain {
            if let Ok(roots) = from_json::<TrustRoots>(&bytes, "trust roots") {
                roots
                    .keys
                    .into_iter()
                    .map(TrustAnchor::from_root)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(CatalogLoadError::from)
            } else {
                let root: TrustRoot = from_json(&bytes, "trust root")?;
                Ok(vec![TrustAnchor::from_root(root)?])
            }
        } else {
            let roots: TrustRoots = from_json(&bytes, "roots.json")?;
            Ok(TrustAnchor::from_roots_file(roots)?)
        };
    }

    let trust_dir = dir.join("trust");
    let mut anchors = Vec::new();

    let prod_roots_path = trust_dir.join("roots.json");
    if prod_roots_path.is_file() {
        let bytes = read_bytes(&prod_roots_path)?;
        let roots: TrustRoots = from_json(&bytes, "roots.json")?;
        anchors.extend(TrustAnchor::from_roots_file(roots)?);
    }

    if options.allow_test_domain {
        let test_root_path = trust_dir.join("test-trust-root.json");
        if test_root_path.is_file() {
            let bytes = read_bytes(&test_root_path)?;
            if let Ok(root) = from_json::<TrustRoot>(&bytes, "test-trust-root.json") {
                anchors.push(TrustAnchor::from_root(root)?);
            } else {
                let roots: TrustRoots = from_json(&bytes, "test-trust-root.json")?;
                for root in roots.keys {
                    anchors.push(TrustAnchor::from_root(root)?);
                }
            }
        }
    }

    if anchors.is_empty() {
        return Err(CatalogLoadError::MissingTrustRoots(trust_dir));
    }

    Ok(anchors)
}

fn revocation_reason_str(reason: RevocationReason) -> &'static str {
    match reason {
        RevocationReason::Security => "security",
        RevocationReason::DataLoss => "data_loss",
        RevocationReason::License => "license",
        RevocationReason::Malfunction => "malfunction",
        RevocationReason::PublisherRequest => "publisher_request",
        RevocationReason::Policy => "policy",
    }
}

fn semver_key(version: &str) -> (u64, u64, u64, &str) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.');
    let major = parts
        .next()
        .and_then(|part| part.parse::<u64>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|part| part.parse::<u64>().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|part| part.parse::<u64>().ok())
        .unwrap_or(0);
    (major, minor, patch, version)
}

fn pick_current_release_idx(
    package_id: &str,
    releases: &[ReleaseEntry],
    revoked_map: &BTreeMap<(String, String), String>,
) -> usize {
    let is_live = |entry: &ReleaseEntry| {
        entry.state == ReleaseState::Published
            && !revoked_map.contains_key(&(package_id.to_owned(), entry.version.clone()))
    };
    releases
        .iter()
        .enumerate()
        .filter(|(_, entry)| is_live(entry))
        .max_by(|(_, left), (_, right)| semver_key(&left.version).cmp(&semver_key(&right.version)))
        .or_else(|| {
            releases.iter().enumerate().max_by(|(_, left), (_, right)| {
                semver_key(&left.version).cmp(&semver_key(&right.version))
            })
        })
        .map_or(0, |(idx, _)| idx)
}

struct VerifiedCatalogData {
    sequence: u64,
    releases: Vec<BundledRelease>,
    metadata: BTreeMap<PackageId, PackageCatalogMeta>,
}

fn catalog_from_verified(
    index: Index,
    revocations: Option<RevocationList>,
) -> Result<VerifiedCatalogData, CatalogLoadError> {
    let mut revoked_map = BTreeMap::new();
    if let Some(list) = revocations {
        for entry in list.entries {
            revoked_map.insert(
                (entry.id, entry.version),
                revocation_reason_str(entry.revocation.reason).to_owned(),
            );
        }
    }

    let mut releases = Vec::new();
    let mut metadata = BTreeMap::new();

    for package in index.packages {
        let package_id = PackageId::parse(&package.id)
            .map_err(|_| CatalogLoadError::InvalidPackageId(package.id.clone()))?;
        let current_idx = pick_current_release_idx(&package.id, &package.releases, &revoked_map);

        let mut search_parts = Vec::with_capacity(1 + package.card.locales.len() * 2);
        search_parts.push(package.id.to_ascii_lowercase());
        for text in package.card.locales.values() {
            search_parts.push(text.name.to_lowercase());
            search_parts.push(text.summary.to_lowercase());
        }

        let mut declared_permissions = BTreeMap::new();
        let mut dependencies = BTreeMap::new();

        for (idx, entry) in package.releases.iter().enumerate() {
            let version = Version::parse(&entry.version)
                .map_err(|_| CatalogLoadError::InvalidVersion(entry.version.clone()))?;
            let list_revocation = revoked_map
                .get(&(package.id.clone(), entry.version.clone()))
                .cloned();
            let entry_revocation = entry
                .revocation
                .as_ref()
                .map(|rev| revocation_reason_str(rev.reason).to_owned());
            let revocation_reason = list_revocation.or(entry_revocation);
            let is_revoked = entry.state == ReleaseState::Revoked || revocation_reason.is_some();

            let admission = if is_revoked {
                Admission::Revoked
            } else if entry.content_hash.is_placeholder() {
                Admission::NotBundled
            } else {
                Admission::Allowed
            };

            declared_permissions.insert(version.clone(), entry.permissions.clone());
            dependencies.insert(
                version.clone(),
                entry
                    .dependencies
                    .iter()
                    .map(|dep| dep.id.clone())
                    .collect(),
            );

            releases.push(BundledRelease {
                facts: ReleaseFacts {
                    package_id: package_id.clone(),
                    version,
                    admission,
                    data_version: 1,
                    settings_schema_version: 1,
                    default_settings: serde_json::json!({}),
                    parts: BTreeSet::new(),
                    restart: None,
                    requested_permissions: Vec::new(),
                    published_at: Some(entry.published_at),
                    content_hash: entry.content_hash.to_string(),
                    revocation_reason,
                },
                current: idx == current_idx,
            });
        }

        metadata.insert(
            package_id,
            PackageCatalogMeta {
                publisher_id: package.publisher.id,
                categories: package.card.categories,
                search_text: search_parts.join("\n"),
                declared_permissions,
                dependencies,
            },
        );
    }

    Ok(VerifiedCatalogData {
        sequence: index.sequence,
        releases,
        metadata,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ControlManifest {
    id: String,
    version: String,
    publisher: ControlPublisher,
    #[serde(default)]
    display: Option<ControlDisplay>,
    #[serde(default)]
    permissions: Vec<ControlPermission>,
    #[serde(default)]
    settings: Vec<ControlSetting>,
}

#[derive(Deserialize)]
struct ControlPublisher {
    id: String,
}

#[derive(Deserialize)]
struct ControlDisplay {
    #[serde(default)]
    categories: Vec<String>,
}

#[derive(Deserialize)]
struct ControlPermission {
    capability: String,
}

#[derive(Deserialize)]
struct ControlSetting {
    key: String,
    #[serde(default)]
    default: Option<serde_json::Value>,
}

fn load_control_package(
    dir: &Path,
) -> Result<(BundledRelease, PackageId, PackageCatalogMeta), CatalogLoadError> {
    let manifest_path = dir.join("rox.control-package").join("rox-extension.json");
    let bytes = read_bytes(&manifest_path)?;
    let manifest: ControlManifest =
        serde_json::from_slice(&bytes).map_err(|err| CatalogLoadError::ControlPackageInvalid {
            path: manifest_path.clone(),
            reason: err.to_string(),
        })?;
    if manifest.id != "rox.control-package" {
        return Err(CatalogLoadError::ControlPackageInvalid {
            path: manifest_path,
            reason: format!("expected id `rox.control-package`, found `{}`", manifest.id),
        });
    }
    let package_id = PackageId::parse(&manifest.id)
        .map_err(|_| CatalogLoadError::InvalidPackageId(manifest.id.clone()))?;
    let version = Version::parse(&manifest.version)
        .map_err(|_| CatalogLoadError::InvalidVersion(manifest.version.clone()))?;

    let mut default_settings = serde_json::Map::new();
    for setting in manifest.settings {
        if let Some(default) = setting.default {
            default_settings.insert(setting.key, default);
        }
    }

    let mut permissions: Vec<String> = manifest
        .permissions
        .into_iter()
        .map(|perm| perm.capability)
        .collect();
    permissions.sort();
    permissions.dedup();

    let mut declared_permissions = BTreeMap::new();
    declared_permissions.insert(version.clone(), permissions);
    let mut dependencies = BTreeMap::new();
    dependencies.insert(version.clone(), Vec::new());

    let categories = manifest
        .display
        .map(|display| display.categories)
        .unwrap_or_default();
    let content_hash = format!("sha256:{}", Sha256Hex::digest(&bytes));

    let release = BundledRelease {
        facts: ReleaseFacts {
            package_id: package_id.clone(),
            version,
            admission: Admission::Allowed,
            data_version: 1,
            settings_schema_version: 1,
            default_settings: serde_json::Value::Object(default_settings),
            parts: BTreeSet::new(),
            restart: None,
            requested_permissions: Vec::new(),
            published_at: None,
            content_hash,
            revocation_reason: None,
        },
        current: true,
    };

    let meta = PackageCatalogMeta {
        publisher_id: manifest.publisher.id,
        categories,
        search_text: manifest.id.to_ascii_lowercase(),
        declared_permissions,
        dependencies,
    };

    Ok((release, package_id, meta))
}

impl BuiltinCatalog {
    /// Load and cryptographically verify the signed catalog from `dir` (typically the repository
    /// `extensions/` directory) at the current wall-clock time.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogLoadError`] if trust roots are missing, any file cannot be read, or
    /// Ed25519 signature / domain / expiry / schema verification fails.
    pub fn from_repo_extensions_dir(
        dir: &Path,
        options: CatalogLoadOptions,
    ) -> Result<Self, CatalogLoadError> {
        Self::from_repo_extensions_dir_at(dir, options, Utc::now())
    }

    /// Load and verify the signed catalog from `dir` at an explicit timestamp `now` (used by tests).
    ///
    /// # Errors
    ///
    /// Returns [`CatalogLoadError`] if trust roots are missing or verification fails.
    pub fn from_repo_extensions_dir_at(
        dir: &Path,
        options: CatalogLoadOptions,
        now: DateTime<Utc>,
    ) -> Result<Self, CatalogLoadError> {
        let anchors = load_trust_anchors(dir, &options)?;
        let accepted_domains: &[TrustDomain] = if options.allow_test_domain {
            &[TrustDomain::Production, TrustDomain::Test]
        } else {
            &[TrustDomain::Production]
        };

        let index_dir = dir.join("index");
        let index_bytes = read_bytes(&index_dir.join("index.json"))?;
        let index_sig_bytes = read_bytes(&index_dir.join("index.json.sig"))?;
        let index_sig: SignatureEnvelope = from_json(&index_sig_bytes, "index.json.sig")?;

        let ctx = VerifyContext {
            anchors: &anchors,
            accepted_domains,
            now,
            min_sequence: 1,
            previous: None,
        };
        let verified_index = verify_signed_index(&index_bytes, &index_sig, &ctx)?;

        let rev_path = index_dir.join("revocations.json");
        let rev_sig_path = index_dir.join("revocations.json.sig");
        let verified_revocations = if rev_path.is_file() && rev_sig_path.is_file() {
            let rev_bytes = read_bytes(&rev_path)?;
            let rev_sig_bytes = read_bytes(&rev_sig_path)?;
            let rev_sig: SignatureEnvelope = from_json(&rev_sig_bytes, "revocations.json.sig")?;
            Some(verify_signed_revocations(
                &rev_bytes,
                &rev_sig,
                &verified_index,
                &ctx,
                1,
            )?)
        } else {
            None
        };

        let VerifiedCatalogData {
            sequence,
            mut releases,
            mut metadata,
        } = catalog_from_verified(verified_index, verified_revocations)?;

        // Never allow the test-only control package outside a test trust domain.
        if options.allow_test_domain && options.include_control {
            let (control_release, control_id, control_meta) = load_control_package(dir)?;
            metadata.entry(control_id).or_insert_with(|| {
                releases.push(control_release);
                control_meta
            });
        }

        Ok(Self::with_metadata(sequence, releases, metadata))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use chrono::TimeZone;

    fn repo_extensions_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../extensions")
    }

    fn valid_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 12, 0, 0, 0).unwrap()
    }

    #[test]
    fn loads_all_50_signed_packages_with_both_versions_and_excludes_control_by_default() {
        let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            valid_now(),
        )
        .expect("signed 50-package catalog must verify cleanly");

        let current_count = catalog.releases().iter().filter(|rel| rel.current).count();
        assert_eq!(current_count, 50, "expected exactly 50 published packages");
        assert_eq!(
            catalog.releases().len(),
            100,
            "expected 0.1.0 and 0.1.1 for all 50 packages"
        );

        let control = PackageId::parse("rox.control-package").unwrap();
        assert!(
            catalog.current_of(&control).is_none(),
            "rox.control-package must not leak into default catalog"
        );

        let board = PackageId::parse("rox.activity-board").unwrap();
        let current = catalog
            .current_of(&board)
            .expect("rox.activity-board present");
        assert_eq!(current.version.as_str(), "0.1.1");
        assert_eq!(current.admission, Admission::Allowed);
        assert_eq!(catalog.versions_of(&board), vec!["0.1.1", "0.1.0"]);
        assert!(
            catalog
                .categories_of(&board)
                .iter()
                .any(|cat| cat == "agents")
        );
        assert!(catalog.matches_query(&board, "activity"));
    }

    #[test]
    fn include_control_option_appends_control_package_only_in_local_domain() {
        let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: true,
                trust_roots_file: None,
            },
            valid_now(),
        )
        .expect("catalog with control package must load in test domain");

        let current_count = catalog.releases().iter().filter(|rel| rel.current).count();
        assert_eq!(current_count, 51);
        let control = PackageId::parse("rox.control-package").unwrap();
        assert_eq!(
            catalog.current_of(&control).unwrap().version.as_str(),
            "0.1.0"
        );
    }

    #[test]
    fn production_mode_refuses_test_signed_index() {
        let result = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: false,
                include_control: true,
                trust_roots_file: None,
            },
            valid_now(),
        );
        assert!(
            result.is_err(),
            "production mode must reject test-only trust root / index"
        );
    }

    #[test]
    fn tampered_index_bytes_fail_ed25519_verification() {
        let dir = repo_extensions_dir();
        let tmp = std::env::temp_dir().join(format!(
            "rox-catalog-loader-tamper-{}",
            uuid::Uuid::now_v7()
        ));
        std::fs::create_dir_all(tmp.join("index")).unwrap();
        std::fs::create_dir_all(tmp.join("trust")).unwrap();

        let mut index_bytes = std::fs::read(dir.join("index/index.json")).unwrap();
        // Flip one byte inside the JSON payload without breaking syntax (space/char tweak).
        let pos = index_bytes
            .windows(8)
            .position(|window| window == b"Activity")
            .expect("Activity substring in index.json");
        index_bytes[pos] = b'B';
        std::fs::write(tmp.join("index/index.json"), index_bytes).unwrap();
        std::fs::copy(
            dir.join("index/index.json.sig"),
            tmp.join("index/index.json.sig"),
        )
        .unwrap();
        std::fs::copy(
            dir.join("trust/test-trust-root.json"),
            tmp.join("trust/test-trust-root.json"),
        )
        .unwrap();

        let res = BuiltinCatalog::from_repo_extensions_dir_at(
            &tmp,
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            valid_now(),
        );
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(matches!(res, Err(CatalogLoadError::Catalog(_))));
    }
}
