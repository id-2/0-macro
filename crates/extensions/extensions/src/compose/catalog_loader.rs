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
//!   `rox.control-package` without leaking it into the default catalog. An expired
//!   [`TrustDomain::Test`] document still loads, with a warning.
//! - Every release, from the index or the local control package, is `Incompatible` with
//!   `sdk_too_old` or `sdk_too_new` when its `compatibility.sdk` range leaves out this build's SDK,
//!   `capability_unavailable` when `compatibility.requires` names a host feature this build lacks,
//!   and `schema_invalid` when `compatibility.manifestFormat` is newer than this build reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use extension_catalog::CatalogError;
use extension_catalog::canonical::from_json;
use extension_catalog::digest::Sha256Hex;
use extension_catalog::error::TrustFailure;
use extension_catalog::model::{
    Index, ReleaseEntry, ReleaseState, RevocationList, RevocationReason, SignatureEnvelope, Source,
    TrustDomain, TrustRoot, TrustRoots,
};
use extension_catalog::signature::TrustAnchor;
use extension_catalog::verify::{VerifyContext, verify_signed_index, verify_signed_revocations};
use extension_manifest::{
    BotTemplate, Compatibility, ExtensionManifest, HostApi, ProblemCode, SemVer, SemVerRange,
    Setting, check_api_fit,
};
use serde::Deserialize;
use uuid::Uuid;

use super::agent_context::AgentContextDecl;
use super::dispatch::{ToolEntry, tool_entries};
use super::test_bundle;
use super::{BuiltinCatalog, BundledRelease, PackageCatalogMeta};
use crate::domain::authority::capability::{Capability, CapabilityStatus, ObjectKind, Scope};
use crate::domain::authority::ids::TeamId;
use crate::domain::models::{
    Admission, ErrorCode, PackageId, PartId, ReleaseFacts, RequestedPermission, Version,
};
use crate::domain::slot_holders::{SlotClaim, slot_claims};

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
    /// The files of the test bundle do not match its signed release.
    #[error("invalid test bundle: {0}")]
    TestBundleInvalid(String),
}

pub(super) fn read_bytes(path: &Path) -> Result<Vec<u8>, CatalogLoadError> {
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

/// Runs `verify` at `now`. When `allow_expired` is set and the only failure is the expiry date, logs
/// a warning and verifies again just before that date, so every other check still applies.
fn verify_document<T>(
    document: &str,
    allow_expired: bool,
    now: DateTime<Utc>,
    verify: impl Fn(DateTime<Utc>) -> Result<T, CatalogError>,
) -> Result<T, CatalogError> {
    let result = verify(now);
    let Err(CatalogError::TrustFailed(TrustFailure::Expired(at))) = &result else {
        return result;
    };
    let Ok(expires_at) = DateTime::parse_from_rfc3339(at) else {
        return result;
    };
    if !allow_expired {
        return result;
    }
    tracing::warn!(
        document,
        %expires_at,
        "test-signed extensions catalog document expired; loading it because this is a local environment"
    );
    verify(expires_at.with_timezone(&Utc) - TimeDelta::seconds(1))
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

/// `Allowed`, or `Incompatible` with the first code [`check_api_fit`] reports against `host`:
/// `schema_invalid` for a manifest format it does not read, `capability_unavailable` for a
/// required feature it lacks, `sdk_too_old` or `sdk_too_new`. Every source (the signed index and
/// the local control package) goes through here, so no client loads a release built for another
/// extension API.
fn api_admission<S: AsRef<str>>(
    sdk: &SemVerRange,
    manifest_format: Option<u32>,
    requires: impl IntoIterator<Item = S>,
    host: &HostApi,
) -> Admission {
    match check_api_fit(sdk, manifest_format, requires, host).first() {
        None => Admission::Allowed,
        Some(problem) => Admission::Incompatible(match problem.code {
            ProblemCode::SdkTooOld => ErrorCode::SdkTooOld,
            ProblemCode::SdkTooNew => ErrorCode::SdkTooNew,
            ProblemCode::CapabilityUnavailable => ErrorCode::CapabilityUnavailable,
            // `check_api_fit` reports `schema_invalid` only for the manifest format.
            _ => ErrorCode::SchemaInvalid,
        }),
    }
}

/// [`api_admission`] of one signed index release.
fn index_admission(
    compatibility: &extension_catalog::model::Compatibility,
    host: &HostApi,
) -> Result<Admission, CatalogLoadError> {
    Ok(api_admission(
        &sdk_range(&compatibility.sdk)?,
        compatibility.manifest_format,
        &compatibility.requires,
        host,
    ))
}

fn sdk_range(
    range: &extension_catalog::model::VersionRange,
) -> Result<SemVerRange, CatalogLoadError> {
    let parse = |raw: &str| {
        SemVer::parse(raw).map_err(|_| CatalogLoadError::InvalidVersion(raw.to_owned()))
    };
    Ok(SemVerRange {
        min: parse(&range.min)?,
        below: parse(&range.below)?,
    })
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

/// Build a canonical install-time `Scope` for an enforced, standing-grant capability.
///
/// Executor-only and reserved capabilities (or non-standing lease capabilities) return `None`
/// because install-time standing grants only cover enforced standing capabilities.
fn default_scope_for_capability(package_id: &str, capability: Capability) -> Option<Scope> {
    if capability.status() != CapabilityStatus::Enforced || !capability.allows_standing() {
        return None;
    }
    let scope = match capability {
        Capability::TasksRead
        | Capability::TasksWrite
        | Capability::DocumentsRead
        | Capability::DocumentsWrite
        | Capability::AttachmentsRead
        | Capability::ProjectsRead
        | Capability::SessionsRead
        | Capability::SessionsLink
        | Capability::UsageRead
        | Capability::RuntimesRead
        | Capability::ModelCall
        | Capability::SessionsStart
        | Capability::DictationTranscribe
        | Capability::UiSplit => Scope::Team {
            id: TeamId(Uuid::nil()),
        },
        Capability::MemoryRead | Capability::MemoryWrite => Scope::Project { id: Uuid::nil() },
        Capability::SessionsWrite | Capability::SessionsShare => Scope::Entities {
            object: ObjectKind::AgentSession,
            ids: BTreeSet::new(),
        },
        Capability::MessagesRead | Capability::MessagesWrite => Scope::Entities {
            object: ObjectKind::Channel,
            ids: BTreeSet::new(),
        },
        Capability::NetworkConnect => Scope::Hosts {
            patterns: BTreeSet::from(["api.rox.local".to_owned()]),
            ports: BTreeSet::from([443]),
        },
        Capability::ConnectionsUse | Capability::ConnectionsManage => Scope::Connection {
            slug: package_id.to_owned(),
        },
        Capability::SecretsUse => Scope::SecretOperation {
            secret_ref: format!("{package_id}:default"),
            allowed_hosts: BTreeSet::from(["api.rox.local".to_owned()]),
            ports: BTreeSet::from([443]),
            operations: BTreeSet::new(),
        },
        Capability::CatalogPropose => Scope::CuratorQueue,
        Capability::FilesRead
        | Capability::FilesWrite
        | Capability::NetworkPublish
        | Capability::ProcessLaunch
        | Capability::ComputerControl
        | Capability::ProfileRead
        | Capability::ProfileWrite
        | Capability::AgentsDelegate
        | Capability::JournalRead => return None,
    };
    Some(scope)
}

#[derive(Deserialize)]
struct ReleasePermissionsDoc {
    #[serde(default)]
    permissions: Vec<String>,
}

/// Read `releases/<package_id>/<version>/release.json` permissions if present on disk.
fn load_release_json_permissions(dir: &Path, package_id: &str, version: &str) -> Vec<String> {
    let path = dir
        .join("releases")
        .join(package_id)
        .join(version)
        .join("release.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return Vec::new();
    };
    serde_json::from_slice::<ReleasePermissionsDoc>(&bytes)
        .map(|doc| doc.permissions)
        .unwrap_or_default()
}

/// `panel` contributions with `placement: rail` in a manifest JSON value.
fn count_rail_panels(manifest: &serde_json::Value) -> u32 {
    let count = manifest
        .get("contributions")
        .and_then(serde_json::Value::as_array)
        .map_or(0, |contributions| {
            contributions
                .iter()
                .filter(|contribution| {
                    contribution.get("kind").and_then(serde_json::Value::as_str) == Some("panel")
                        && contribution
                            .get("placement")
                            .and_then(serde_json::Value::as_str)
                            == Some("rail")
                })
                .count()
        });
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Exclusive places a manifest JSON value claims. A manifest that does not
/// decode claims none: the catalog admits it on its own checks.
fn manifest_slot_claims(manifest: &serde_json::Value) -> Vec<SlotClaim> {
    extension_manifest::decode_manifest(manifest)
        .map(|decoded| slot_claims(&decoded))
        .unwrap_or_default()
}

/// Declared `agentTool` entries of a manifest JSON value.
fn manifest_tool_entries(manifest: &serde_json::Value) -> Option<Vec<ToolEntry>> {
    extension_manifest::decode_manifest(manifest)
        .ok()
        .map(|decoded| tool_entries(&decoded))
}

/// Default settings object collected from every setting declaration in `manifest`.
fn extract_default_settings(manifest: &ExtensionManifest) -> serde_json::Value {
    let mut defaults = serde_json::Map::new();
    for setting in &manifest.settings {
        let (key, value) = match setting {
            Setting::Boolean { key, default, .. } => {
                (key.as_str(), serde_json::Value::Bool(*default))
            }
            Setting::String { key, default, .. } => {
                (key.as_str(), serde_json::Value::String(default.clone()))
            }
            Setting::Number { key, default, .. } => {
                let Some(num) = serde_json::Number::from_f64(*default) else {
                    continue;
                };
                (key.as_str(), serde_json::Value::Number(num))
            }
            Setting::Enum { key, default, .. } => (
                key.as_str(),
                serde_json::Value::String(default.as_str().to_owned()),
            ),
            Setting::Json { key, default, .. } => (key.as_str(), default.clone()),
        };
        defaults.insert(key.to_owned(), value);
    }
    serde_json::Value::Object(defaults)
}

/// What [`load_manifest_facts`] reads from one manifest.
struct ManifestFacts {
    rail_panels: u32,
    slot_claims: Vec<SlotClaim>,
    agent_context: AgentContextDecl,
    bot_template: Option<BotTemplate>,
    tool_entries: Option<Vec<ToolEntry>>,
    data_version: u32,
    settings_schema_version: u32,
    default_settings: serde_json::Value,
    parts: BTreeSet<PartId>,
}

/// Rail panels, slot claims, agent context, bot template, agent tools, and release metadata of each
/// manifest version on disk for `package_id`: `<id>/rox-extension.json` (or
/// `catalog/bots/<id>/rox-extension.json` for a bot template, falling back to
/// `<parent>/apps/web/src/extensions/<id>/rox-extension.json` in dev checkouts) and
/// `<id>/previous/<version>/rox-extension.json`. A manifest for another package is skipped.
fn load_manifest_facts(dir: &Path, package_id: &str) -> BTreeMap<String, ManifestFacts> {
    let package_dir = dir.join(package_id);
    let primary_manifest = package_dir.join("rox-extension.json");
    let bot_manifest = dir
        .join("catalog/bots")
        .join(package_id)
        .join("rox-extension.json");
    let mut paths = Vec::new();
    if primary_manifest.is_file() {
        paths.push(primary_manifest);
    } else if bot_manifest.is_file() {
        paths.push(bot_manifest);
    } else if let Some(dev_manifest) = dir
        .parent()
        .map(|parent| {
            parent
                .join("apps")
                .join("web")
                .join("src")
                .join("extensions")
                .join(package_id)
                .join("rox-extension.json")
        })
        .filter(|path| path.is_file())
    {
        paths.push(dev_manifest);
    }
    if let Ok(entries) = std::fs::read_dir(package_dir.join("previous")) {
        paths.extend(
            entries
                .flatten()
                .map(|entry| entry.path().join("rox-extension.json")),
        );
    }
    let mut facts_by_version = BTreeMap::new();
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        if manifest.get("id").and_then(serde_json::Value::as_str) != Some(package_id) {
            continue;
        }
        let Some(version) = manifest.get("version").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let facts = match extension_manifest::decode_manifest(&manifest) {
            Ok(decoded) => {
                let parts = decoded
                    .parts
                    .iter()
                    .filter_map(|part| PartId::parse(part.id.as_str()).ok())
                    .collect();
                ManifestFacts {
                    rail_panels: count_rail_panels(&manifest),
                    slot_claims: slot_claims(&decoded),
                    agent_context: AgentContextDecl::of_manifest_value(&manifest),
                    bot_template: decoded.bot_template.clone(),
                    tool_entries: Some(tool_entries(&decoded)),
                    data_version: decoded.data_version,
                    // ExtensionManifest does not define a settingsSchemaVersion field yet.
                    settings_schema_version: 1,
                    default_settings: extract_default_settings(&decoded),
                    parts,
                }
            }
            Err(problems) => {
                if manifest.get("botTemplate").is_some() {
                    tracing::error!(?problems, "a bot template does not decode");
                }
                ManifestFacts {
                    rail_panels: count_rail_panels(&manifest),
                    slot_claims: Vec::new(),
                    agent_context: AgentContextDecl::of_manifest_value(&manifest),
                    bot_template: None,
                    tool_entries: None,
                    data_version: 1,
                    settings_schema_version: 1,
                    default_settings: serde_json::json!({}),
                    parts: BTreeSet::new(),
                }
            }
        };
        facts_by_version.insert(version.to_owned(), facts);
    }
    facts_by_version
}

/// Convert declared capability strings into valid `RequestedPermission` entries for install plans.
fn build_requested_permissions(
    package_id: &str,
    capabilities: &[String],
) -> Vec<RequestedPermission> {
    let mut requested = Vec::new();
    for raw in capabilities {
        let Some(capability) = Capability::parse(raw) else {
            continue;
        };
        let Some(scope) = default_scope_for_capability(package_id, capability) else {
            continue;
        };
        if let Ok(scope_json) = serde_json::to_value(&scope) {
            requested.push(RequestedPermission {
                capability: capability.as_str().to_owned(),
                scope: scope_json,
            });
        }
    }
    requested
}

/// Index upstream repository, directory path, and derived upstream slug tokens for search.
fn push_upstream_search_tokens(package_id: &str, source: &Source, search_parts: &mut Vec<String>) {
    if let Some(upstream) = &source.upstream {
        let repo_lower = upstream.repository.trim().to_ascii_lowercase();
        if !repo_lower.is_empty() {
            search_parts.push(repo_lower.clone());
            if let Some(repo_name) = repo_lower
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .map(|name| name.trim_end_matches(".git"))
                && !repo_name.is_empty()
            {
                search_parts.push(repo_name.to_owned());
                if let Some(stripped) = repo_name.strip_prefix("bb-plugin-")
                    && !stripped.is_empty()
                {
                    search_parts.push(stripped.to_owned());
                }
            }
        }
        if let Some(path) = &upstream.path {
            let path_lower = path.trim().to_ascii_lowercase();
            if !path_lower.is_empty() {
                search_parts.push(path_lower.clone());
                let segments: Vec<&str> = path_lower
                    .split('/')
                    .filter(|segment| !segment.is_empty())
                    .collect();
                if let Some(leaf) = segments.last().copied() {
                    search_parts.push(leaf.to_owned());
                    if repo_lower.contains("deepseek-harness") {
                        search_parts.push(format!("dsh-{leaf}"));
                        search_parts.push(format!("@deepseek-ai/dsh-{leaf}"));
                        if segments.len() >= 2 {
                            let group = segments[segments.len() - 2];
                            if group != "packages" {
                                search_parts.push(format!("dsh-{group}-{leaf}"));
                                search_parts.push(format!("@deepseek-ai/dsh-{group}-{leaf}"));
                            }
                        }
                    }
                }
            }
        }
    }

    // Clean-room and renamed BB adaptations whose catalog slug differs from the upstream path/id.
    match package_id {
        "rox.shared-notes" => search_parts.push("simple-notes".to_owned()),
        "rox.specialists" => search_parts.push("bots-sidebar".to_owned()),
        _ => {}
    }
}

struct VerifiedCatalogData {
    sequence: u64,
    releases: Vec<BundledRelease>,
    metadata: BTreeMap<PackageId, PackageCatalogMeta>,
}

fn catalog_from_verified(
    dir: &Path,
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

        let mut search_parts = Vec::with_capacity(4 + package.card.locales.len() * 2);
        search_parts.push(package.id.to_ascii_lowercase());
        for text in package.card.locales.values() {
            search_parts.push(text.name.to_lowercase());
            search_parts.push(text.summary.to_lowercase());
        }
        push_upstream_search_tokens(&package.id, &package.source, &mut search_parts);

        let mut declared_permissions = BTreeMap::new();
        let mut dependencies = BTreeMap::new();
        let manifest_rail_panels = load_manifest_facts(dir, &package.id);
        let mut rail_panels = BTreeMap::new();
        let mut slot_claims = BTreeMap::new();
        let mut agent_context = BTreeMap::new();
        let mut bot_templates = BTreeMap::new();
        let mut tool_entries_by_version = BTreeMap::new();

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
                index_admission(&entry.compatibility, &HostApi::current())?
            };

            let release_permissions = if entry.permissions.is_empty() {
                load_release_json_permissions(dir, &package.id, &entry.version)
            } else {
                entry.permissions.clone()
            };
            let requested_permissions =
                build_requested_permissions(&package.id, &release_permissions);

            declared_permissions.insert(version.clone(), release_permissions);
            let (data_version, settings_schema_version, default_settings, parts) =
                if let Some(facts) = manifest_rail_panels.get(&entry.version) {
                    rail_panels.insert(version.clone(), facts.rail_panels);
                    slot_claims.insert(version.clone(), facts.slot_claims.clone());
                    agent_context.insert(version.clone(), facts.agent_context.clone());
                    if let Some(template) = &facts.bot_template {
                        bot_templates.insert(version.clone(), template.clone());
                    }
                    if let Some(entries) = &facts.tool_entries {
                        tool_entries_by_version.insert(version.clone(), entries.clone());
                    }
                    (
                        facts.data_version,
                        facts.settings_schema_version,
                        facts.default_settings.clone(),
                        facts.parts.clone(),
                    )
                } else {
                    (1, 1, serde_json::json!({}), BTreeSet::new())
                };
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
                    data_version,
                    settings_schema_version,
                    default_settings,
                    parts,
                    restart: None,
                    requested_permissions,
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
                rail_panels,
                slot_claims,
                agent_context,
                bot_templates,
                tool_entries: tool_entries_by_version,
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
    compatibility: Compatibility,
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

    let requested_permissions = build_requested_permissions(&manifest.id, &permissions);

    let mut declared_permissions = BTreeMap::new();
    declared_permissions.insert(version.clone(), permissions);
    let mut dependencies = BTreeMap::new();
    dependencies.insert(version.clone(), Vec::new());

    let categories = manifest
        .display
        .map(|display| display.categories)
        .unwrap_or_default();
    let content_hash = format!("sha256:{}", Sha256Hex::digest(&bytes));
    let mut rail_panels = BTreeMap::new();
    let mut slot_claims = BTreeMap::new();
    let mut agent_context = BTreeMap::new();
    let mut tool_entries_by_version = BTreeMap::new();
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
        rail_panels.insert(version.clone(), count_rail_panels(&value));
        slot_claims.insert(version.clone(), manifest_slot_claims(&value));
        agent_context.insert(version.clone(), AgentContextDecl::of_manifest_value(&value));
        if let Some(entries) = manifest_tool_entries(&value) {
            tool_entries_by_version.insert(version.clone(), entries);
        }
    }

    let release = BundledRelease {
        facts: ReleaseFacts {
            package_id: package_id.clone(),
            version,
            admission: api_admission(
                &manifest.compatibility.sdk,
                manifest.compatibility.manifest_format,
                manifest
                    .compatibility
                    .requires
                    .iter()
                    .map(|feature| feature.as_str()),
                &HostApi::current(),
            ),
            data_version: 1,
            settings_schema_version: 1,
            default_settings: serde_json::Value::Object(default_settings),
            parts: BTreeSet::new(),
            restart: None,
            requested_permissions,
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
        rail_panels,
        slot_claims,
        agent_context,
        bot_templates: BTreeMap::new(),
        tool_entries: tool_entries_by_version,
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

        let context_at = |now| VerifyContext {
            anchors: &anchors,
            accepted_domains,
            now,
            min_sequence: 1,
            previous: None,
        };
        // Nobody re-signs the test catalog on a schedule, so its age must not stop local startup.
        let allow_expired = |envelope: &SignatureEnvelope| {
            options.allow_test_domain && envelope.trust_domain == TrustDomain::Test
        };
        let verified_index =
            verify_document("index.json", allow_expired(&index_sig), now, |now| {
                verify_signed_index(&index_bytes, &index_sig, &context_at(now))
            })?;

        let rev_path = index_dir.join("revocations.json");
        let rev_sig_path = index_dir.join("revocations.json.sig");
        let verified_revocations = if rev_path.is_file() && rev_sig_path.is_file() {
            let rev_bytes = read_bytes(&rev_path)?;
            let rev_sig_bytes = read_bytes(&rev_sig_path)?;
            let rev_sig: SignatureEnvelope = from_json(&rev_sig_bytes, "revocations.json.sig")?;
            Some(verify_document(
                "revocations.json",
                allow_expired(&rev_sig),
                now,
                |now| {
                    verify_signed_revocations(
                        &rev_bytes,
                        &rev_sig,
                        &verified_index,
                        &context_at(now),
                        1,
                    )
                },
            )?)
        } else {
            None
        };

        let test_signed =
            options.allow_test_domain && verified_index.trust_domain == TrustDomain::Test;
        let VerifiedCatalogData {
            sequence,
            mut releases,
            mut metadata,
        } = catalog_from_verified(dir, verified_index, verified_revocations)?;

        // A production-signed index never makes the server hand out code.
        let bundle = if test_signed {
            test_bundle::load(dir, &releases)?
        } else {
            None
        };

        // Never allow the test-only control package outside a test trust domain.
        if options.allow_test_domain && options.include_control {
            let (control_release, control_id, control_meta) = load_control_package(dir)?;
            metadata.entry(control_id).or_insert_with(|| {
                releases.push(control_release);
                control_meta
            });
        }

        let mut catalog = Self::with_metadata(sequence, releases, metadata);
        catalog.test_bundle = bundle.map(Arc::new);
        Ok(catalog)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn invalid_manifest_does_not_claim_to_have_no_agent_tools() {
        assert!(manifest_tool_entries(&serde_json::json!({})).is_none());
    }

    fn repo_extensions_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../extensions")
    }

    /// While the committed catalog and the key that signed it are valid.
    fn valid_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 22, 0, 0, 0).unwrap()
    }

    fn test_options(include_control: bool) -> CatalogLoadOptions {
        CatalogLoadOptions {
            allow_test_domain: true,
            include_control,
            trust_roots_file: None,
        }
    }

    /// A copy of the repository catalog with `change` applied to the index and the control
    /// manifest replaced by `control`, both signed again with a fresh test key.
    fn resigned_catalog(change: impl FnOnce(&mut Index), control: &serde_json::Value) -> PathBuf {
        resigned_catalog_with(change, |_| {}, control)
    }

    /// [`resigned_catalog`] that also applies `revoke` to the revocation list.
    fn resigned_catalog_with(
        change: impl FnOnce(&mut Index),
        revoke: impl FnOnce(&mut RevocationList),
        control: &serde_json::Value,
    ) -> PathBuf {
        use extension_catalog::canonical::to_canonical_json;
        use extension_catalog::model::SignatureContext;
        use extension_catalog::signature::CatalogSigningKey;

        let source = repo_extensions_dir();
        let dir = std::env::temp_dir().join(format!("rox-catalog-loader-{}", Uuid::now_v7()));
        for sub in ["index", "trust", "rox.control-package"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let key = CatalogSigningKey::generate_test();
        let mut index: Index = from_json(
            &std::fs::read(source.join("index/index.json")).unwrap(),
            "index",
        )
        .unwrap();
        index.trust_domain = TrustDomain::Test;
        index.generated_at = valid_now() - TimeDelta::days(1);
        index.expires_at = valid_now() + TimeDelta::days(29);
        change(&mut index);
        let index_bytes = to_canonical_json(&index).unwrap();
        let mut list: RevocationList = from_json(
            &std::fs::read(source.join("index/revocations.json")).unwrap(),
            "revocations",
        )
        .unwrap();
        list.trust_domain = TrustDomain::Test;
        list.generated_at = valid_now() - TimeDelta::days(1);
        list.expires_at = valid_now() + TimeDelta::days(6);
        revoke(&mut list);
        let list_bytes = to_canonical_json(&list).unwrap();
        for (name, bytes, envelope) in [
            (
                "index/index.json",
                &index_bytes,
                key.sign(
                    SignatureContext::Index,
                    &index.catalog_id,
                    index.sequence,
                    &index_bytes,
                ),
            ),
            (
                "index/revocations.json",
                &list_bytes,
                key.sign(
                    SignatureContext::Revocations,
                    &list.catalog_id,
                    list.sequence,
                    &list_bytes,
                ),
            ),
        ] {
            std::fs::write(dir.join(name), bytes).unwrap();
            std::fs::write(
                dir.join(format!("{name}.sig")),
                to_canonical_json(&envelope).unwrap(),
            )
            .unwrap();
        }
        let root = key.trust_root(&index.catalog_id, valid_now() - chrono::TimeDelta::days(1));
        std::fs::write(
            dir.join("trust/test-trust-root.json"),
            to_canonical_json(&root).unwrap(),
        )
        .unwrap();
        std::fs::write(
            dir.join("rox.control-package/rox-extension.json"),
            serde_json::to_vec(control).unwrap(),
        )
        .unwrap();
        dir
    }

    fn control_manifest() -> serde_json::Value {
        serde_json::from_slice(
            &std::fs::read(repo_extensions_dir().join("rox.control-package/rox-extension.json"))
                .unwrap(),
        )
        .unwrap()
    }

    fn release_mut<'a>(index: &'a mut Index, package: &str, version: &str) -> &'a mut ReleaseEntry {
        index
            .packages
            .iter_mut()
            .find(|entry| entry.id == package)
            .and_then(|entry| entry.releases.iter_mut().find(|rel| rel.version == version))
            .unwrap_or_else(|| panic!("{package}@{version} is in the index"))
    }

    fn set_sdk(index: &mut Index, package: &str, version: &str, min: &str, below: &str) {
        let release = release_mut(index, package, version);
        release.compatibility.sdk.min = min.to_owned();
        release.compatibility.sdk.below = below.to_owned();
    }

    fn admission_of(catalog: &BuiltinCatalog, package: &str, version: &str) -> Admission {
        catalog
            .releases_of(&PackageId::parse(package).unwrap())
            .into_iter()
            .find(|facts| facts.version.as_str() == version)
            .unwrap_or_else(|| panic!("{package}@{version} is loaded"))
            .admission
    }

    #[test]
    fn a_release_outside_the_host_sdk_is_incompatible_from_every_source() {
        let mut control = control_manifest();
        control["compatibility"]["sdk"] = serde_json::json!({ "min": "0.3.0", "below": "0.4.0" });
        let dir = resigned_catalog(
            |index| {
                set_sdk(index, "rox.team-tasks", "0.1.3", "0.3.0", "0.4.0");
                set_sdk(index, "rox.side-chat", "0.1.3", "0.1.0", "0.2.0");
            },
            &control,
        );
        let catalog =
            BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(true), valid_now());
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = catalog.expect("re-signed catalog verifies");

        assert_eq!(
            admission_of(&catalog, "rox.team-tasks", "0.1.3"),
            Admission::Incompatible(ErrorCode::SdkTooOld)
        );
        assert_eq!(
            admission_of(&catalog, "rox.side-chat", "0.1.3"),
            Admission::Incompatible(ErrorCode::SdkTooNew)
        );
        assert_eq!(
            admission_of(&catalog, "rox.control-package", "0.1.0"),
            Admission::Incompatible(ErrorCode::SdkTooOld)
        );
        assert_eq!(
            admission_of(&catalog, "rox.team-tasks", "0.1.2"),
            Admission::Allowed
        );
    }

    #[test]
    fn a_release_needing_a_missing_feature_or_a_newer_format_is_incompatible_from_every_source() {
        let mut control = control_manifest();
        control["compatibility"]["requires"] = serde_json::json!(["aFutureFeature"]);
        let dir = resigned_catalog(
            |index| {
                release_mut(index, "rox.team-tasks", "0.1.3")
                    .compatibility
                    .requires = vec!["aFutureFeature".to_owned()];
                release_mut(index, "rox.side-chat", "0.1.3")
                    .compatibility
                    .manifest_format = Some(2);
                release_mut(index, "rox.side-chat", "0.1.2")
                    .compatibility
                    .manifest_format = Some(1);
            },
            &control,
        );
        let catalog =
            BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(true), valid_now());
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = catalog.expect("re-signed catalog verifies");

        assert_eq!(
            admission_of(&catalog, "rox.team-tasks", "0.1.3"),
            Admission::Incompatible(ErrorCode::CapabilityUnavailable)
        );
        assert_eq!(
            admission_of(&catalog, "rox.control-package", "0.1.0"),
            Admission::Incompatible(ErrorCode::CapabilityUnavailable)
        );
        assert_eq!(
            admission_of(&catalog, "rox.side-chat", "0.1.3"),
            Admission::Incompatible(ErrorCode::SchemaInvalid)
        );
        assert_eq!(
            admission_of(&catalog, "rox.side-chat", "0.1.2"),
            Admission::Allowed
        );
    }

    #[test]
    fn the_unchanged_signed_index_stays_compatible_on_a_host_with_document_providers() {
        let dir = repo_extensions_dir();
        let bytes = std::fs::read(dir.join("index/index.json")).unwrap();
        let index: Index = from_json(&bytes, "index").unwrap();
        // The new optional fields leave every signed byte where it was.
        assert_eq!(
            extension_catalog::canonical::to_canonical_json(&index).unwrap(),
            bytes
        );
        let catalog =
            BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(false), valid_now())
                .expect("signed catalog verifies");

        let mut documents_host = HostApi::current();
        documents_host
            .features
            .insert("documentProvider".to_owned());
        let mut extensions = 0;
        for release in catalog.releases().iter().filter(|release| release.current) {
            let facts = &release.facts;
            let entry = index
                .packages
                .iter()
                .find(|package| package.id == facts.package_id.as_str())
                .and_then(|package| {
                    package
                        .releases
                        .iter()
                        .find(|entry| entry.version == facts.version.as_str())
                })
                .unwrap();
            assert_eq!(
                facts.admission,
                Admission::Allowed,
                "{}@{}",
                facts.package_id,
                facts.version
            );
            for host in [HostApi::current(), documents_host.clone()] {
                assert_eq!(
                    index_admission(&entry.compatibility, &host).unwrap(),
                    Admission::Allowed,
                    "{}@{}",
                    facts.package_id,
                    facts.version
                );
            }
            if !facts.package_id.as_str().starts_with("rox.bots.") {
                extensions += 1;
            }
        }
        assert_eq!(extensions, 97);
    }

    #[test]
    fn releases_built_for_sdk_0_1_are_incompatible_and_the_new_pair_is_allowed() {
        let dir = repo_extensions_dir();
        let index: Index = from_json(
            &std::fs::read(dir.join("index/index.json")).expect("index.json"),
            "index.json",
        )
        .expect("parse index.json");
        let sdk_0_1_releases: BTreeSet<(String, String)> = index
            .packages
            .iter()
            .flat_map(|pkg| {
                pkg.releases
                    .iter()
                    .filter(|rel| rel.compatibility.sdk.below == "0.2.0")
                    .map(|rel| (pkg.id.clone(), rel.version.clone()))
            })
            .collect();

        let catalog =
            BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(true), valid_now())
                .expect("signed catalog verifies");

        for release in catalog.releases() {
            let facts = &release.facts;
            let key = (
                facts.package_id.as_str().to_owned(),
                facts.version.as_str().to_owned(),
            );
            let expected = if sdk_0_1_releases.contains(&key) {
                Admission::Incompatible(ErrorCode::SdkTooNew)
            } else {
                Admission::Allowed
            };
            assert_eq!(
                facts.admission, expected,
                "{}@{}",
                facts.package_id, facts.version
            );
        }
    }

    #[test]
    fn loads_every_signed_package_with_its_versions_and_excludes_control_by_default() {
        let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            valid_now(),
        )
        .expect("signed catalog must verify cleanly");

        let current_count = catalog.releases().iter().filter(|rel| rel.current).count();
        assert_eq!(
            current_count, 121,
            "expected exactly 50 curated, 24 bots, and 47 Wave 2 extensions"
        );
        assert_eq!(
            catalog.releases().len(),
            298,
            "expected 298 published releases across 121 packages"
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
        assert_eq!(current.version.as_str(), "0.2.0");
        assert_eq!(current.admission, Admission::Allowed);
        assert_eq!(
            catalog.versions_of(&board),
            vec!["0.2.0", "0.1.3", "0.1.2", "0.1.1", "0.1.0"]
        );
        assert!(
            catalog
                .categories_of(&board)
                .iter()
                .any(|cat| cat == "agents")
        );
        assert!(catalog.matches_query(&board, "activity"));
        assert!(catalog.matches_query(&board, "agent-board"));
        assert!(
            !current.requested_permissions.is_empty(),
            "rox.activity-board must carry enforced requested_permissions"
        );
    }

    #[test]
    fn populates_valid_requested_permissions_for_enforced_capabilities() {
        let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            valid_now(),
        )
        .expect("signed catalog must verify cleanly");

        let tasks = PackageId::parse("rox.team-tasks").unwrap();
        let tasks_current = catalog.current_of(&tasks).expect("rox.team-tasks present");
        let task_caps: Vec<&str> = tasks_current
            .requested_permissions
            .iter()
            .map(|perm| perm.capability.as_str())
            .collect();
        assert!(task_caps.contains(&"tasks.read"));
        assert!(task_caps.contains(&"tasks.write"));
        assert!(task_caps.contains(&"sessions.read"));
        assert!(task_caps.contains(&"sessions.start"));

        let mut packages_with_requested = 0usize;
        for release in catalog.releases().iter().filter(|rel| rel.current) {
            if !release.facts.requested_permissions.is_empty() {
                packages_with_requested += 1;
            }
            for perm in &release.facts.requested_permissions {
                let cap = Capability::parse(&perm.capability).expect("known capability");
                assert_eq!(cap.status(), CapabilityStatus::Enforced);
                assert!(cap.allows_standing());
                let scope: Scope =
                    serde_json::from_value(perm.scope.clone()).expect("valid scope json");
                assert!(
                    cap.allows_scope(&scope),
                    "invalid default scope for {} on {}",
                    perm.capability,
                    release.facts.package_id
                );
            }
        }
        assert!(
            packages_with_requested >= 47,
            "expected at least 47 packages with enforced requested_permissions, got {packages_with_requested}"
        );
    }

    #[test]
    fn search_matches_upstream_slugs_and_russian_titles() {
        let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            valid_now(),
        )
        .expect("signed catalog must verify cleanly");

        let cases = [
            (
                "rox.team-tasks",
                &["team-tasks", "tasks", "задачи команды"][..],
            ),
            (
                "rox.side-chat",
                &[
                    "side-chat",
                    "dsh-client-ui-sidechat",
                    "client-ui-sidechat",
                    "боковая беседа",
                ][..],
            ),
            (
                "rox.gitlab-merge-requests",
                &[
                    "gitlab-merge-requests",
                    "dsh-experimental-forge-bundle",
                    "forge-bundle",
                    "панель gitlab",
                ][..],
            ),
            (
                "rox.shared-notes",
                &["simple-notes", "plugins/docs", "совместные заметки"][..],
            ),
            ("rox.specialists", &["bots-sidebar", "специалисты"][..]),
            (
                "rox.agent-browser",
                &["browser-automation", "браузер агента"][..],
            ),
            ("rox.work-progress", &["dsh-timeline", "ход работы"][..]),
        ];

        for (pkg_raw, queries) in cases {
            let pkg = PackageId::parse(pkg_raw).unwrap();
            for query in queries {
                assert!(
                    catalog.matches_query(&pkg, query),
                    "expected {pkg_raw} to match query `{query}`"
                );
            }
        }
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
        assert_eq!(current_count, 122);
        let control = PackageId::parse("rox.control-package").unwrap();
        assert_eq!(
            catalog.current_of(&control).unwrap().version.as_str(),
            "0.1.0"
        );
    }

    /// After both `expiresAt` dates of the committed index and revocation list.
    fn expired_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2030, 1, 1, 0, 0, 0).unwrap()
    }

    #[test]
    fn expired_test_catalog_still_loads_locally() {
        let dir = resigned_catalog(|_| {}, &control_manifest());
        let load = |now| {
            BuiltinCatalog::from_repo_extensions_dir_at(
                &dir,
                CatalogLoadOptions {
                    allow_test_domain: true,
                    include_control: false,
                    trust_roots_file: None,
                },
                now,
            )
            .expect("test-signed catalog loads")
        };
        let current = load(valid_now());
        let expired = load(expired_now());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!expired.releases().is_empty());
        assert_eq!(expired.releases().len(), current.releases().len());
        assert_eq!(expired.package_count(), current.package_count());
    }

    #[test]
    fn expiry_is_enforced_unless_allowed() {
        let expires_at = valid_now();
        let verify = |now: DateTime<Utc>| {
            if now < expires_at {
                Ok(())
            } else {
                Err(CatalogError::TrustFailed(TrustFailure::Expired(
                    expires_at.to_rfc3339(),
                )))
            }
        };
        assert!(matches!(
            verify_document("index.json", false, expired_now(), verify),
            Err(CatalogError::TrustFailed(TrustFailure::Expired(_)))
        ));
        assert!(verify_document("index.json", true, expired_now(), verify).is_ok());
    }

    #[test]
    fn a_revoked_release_stays_revoked_after_the_revocation_list_expires() {
        use extension_catalog::model::{Advisory, Revocation, RevocationAction, RevocationEntry};

        let revocation = Revocation {
            reason: RevocationReason::Security,
            action: RevocationAction::BlockInstall,
            revoked_at: valid_now() - TimeDelta::days(1),
            fixed_in: Some("0.1.3".to_owned()),
            advisory: Advisory {
                en: "Revoked".to_owned(),
                ru: "Отозван".to_owned(),
            },
        };
        let content_hash = std::cell::RefCell::new(None);
        let dir = resigned_catalog_with(
            |index| {
                let release = index
                    .packages
                    .iter_mut()
                    .find(|entry| entry.id == "rox.team-tasks")
                    .and_then(|entry| entry.releases.iter_mut().find(|rel| rel.version == "0.1.2"))
                    .expect("rox.team-tasks@0.1.2 is in the index");
                release.state = ReleaseState::Revoked;
                release.revocation = Some(revocation.clone());
                *content_hash.borrow_mut() = Some(release.content_hash.clone());
            },
            |list| {
                list.entries.push(RevocationEntry {
                    id: "rox.team-tasks".to_owned(),
                    version: "0.1.2".to_owned(),
                    content_hash: content_hash.borrow().clone().expect("index changed first"),
                    revocation: revocation.clone(),
                });
            },
            &control_manifest(),
        );
        // The list expires 2026-12-23 and the index 2027-01-15: one moment past only the
        // list, one past both.
        let list_expired = Utc.with_ymd_and_hms(2026, 12, 30, 0, 0, 0).unwrap();
        let loads = [valid_now(), list_expired, expired_now()]
            .map(|now| BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(false), now));
        let _ = std::fs::remove_dir_all(&dir);

        for (moment, catalog) in ["valid", "list expired", "both expired"].iter().zip(loads) {
            let catalog = catalog.unwrap_or_else(|err| panic!("{moment}: {err}"));
            let facts = catalog
                .releases_of(&PackageId::parse("rox.team-tasks").unwrap())
                .into_iter()
                .find(|facts| facts.version.as_str() == "0.1.2")
                .cloned()
                .expect("rox.team-tasks@0.1.2 is loaded");
            assert_eq!(facts.admission, Admission::Revoked, "{moment}");
            assert_eq!(
                facts.revocation_reason.as_deref(),
                Some("security"),
                "{moment}"
            );
        }
    }

    fn panel(id: &str, placement: &str) -> serde_json::Value {
        serde_json::json!({
            "kind": "panel",
            "id": id,
            "titleKey": "title",
            "placement": placement,
            "handler": "render",
        })
    }

    fn write_manifest(path: &Path, package: &str, version: &str, panels: &[serde_json::Value]) {
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(
            path.join("rox-extension.json"),
            serde_json::to_vec(&serde_json::json!({
                "id": package,
                "version": version,
                "contributions": panels,
            }))
            .unwrap(),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn rail_panels_come_from_each_release_manifest_and_fill_the_rail() {
        use crate::domain::lifecycle::check_rail_room;
        use crate::domain::ports::Catalog;

        let dir = resigned_catalog(|_| {}, &control_manifest());
        write_manifest(
            &dir.join("rox.team-tasks"),
            "rox.team-tasks",
            "0.1.3",
            &[
                panel("a", "rail"),
                panel("b", "rail"),
                panel("c", "rail"),
                panel("d", "side-panel"),
            ],
        );
        write_manifest(
            &dir.join("rox.team-tasks/previous/0.1.2"),
            "rox.team-tasks",
            "0.1.2",
            &[panel("a", "rail")],
        );
        write_manifest(
            &dir.join("rox.side-chat"),
            "rox.side-chat",
            "0.1.3",
            &[panel("a", "rail"), panel("b", "rail"), panel("c", "split")],
        );
        // A manifest that names another package does not count.
        write_manifest(
            &dir.join("rox.activity-board"),
            "rox.side-chat",
            "0.1.3",
            &[panel("a", "rail")],
        );
        let catalog =
            BuiltinCatalog::from_repo_extensions_dir_at(&dir, test_options(false), valid_now());
        let _ = std::fs::remove_dir_all(&dir);
        let catalog = catalog.expect("re-signed catalog verifies");

        let count = |package: &str, version: &str| {
            let catalog = catalog.clone();
            let package = PackageId::parse(package).unwrap();
            let version = Version::parse(version).unwrap();
            async move { catalog.rail_panels(&package, &version).await.unwrap() }
        };
        let tasks = count("rox.team-tasks", "0.1.3").await;
        let side_chat = count("rox.side-chat", "0.1.3").await;
        assert_eq!(tasks, 3);
        assert_eq!(count("rox.team-tasks", "0.1.2").await, 1);
        assert_eq!(count("rox.team-tasks", "0.1.1").await, 0);
        assert_eq!(side_chat, 2);
        assert_eq!(count("rox.activity-board", "0.1.3").await, 0);

        // Three held plus two more is past the four-panel rail.
        assert_eq!(
            check_rail_room(tasks, side_chat),
            Err(ErrorCode::RegistrationSlotTaken)
        );
        assert_eq!(check_rail_room(tasks, 1), Ok(()));
    }

    #[test]
    fn production_mode_refuses_test_signed_index() {
        let dir = resigned_catalog(|_| {}, &control_manifest());
        let result = BuiltinCatalog::from_repo_extensions_dir_at(
            &dir,
            CatalogLoadOptions {
                allow_test_domain: false,
                include_control: true,
                trust_roots_file: None,
            },
            valid_now(),
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            result.is_err(),
            "production mode must reject test-only trust root / index"
        );
    }

    #[test]
    fn production_mode_loads_every_repo_package_and_excludes_control() {
        for now in [valid_now(), Utc::now()] {
            let catalog = BuiltinCatalog::from_repo_extensions_dir_at(
                &repo_extensions_dir(),
                CatalogLoadOptions {
                    allow_test_domain: false,
                    include_control: true,
                    trust_roots_file: None,
                },
                now,
            )
            .expect("committed production catalog must verify in non-local mode");
            assert_eq!(catalog.package_count(), 121);
            assert_eq!(catalog.releases().len(), 298);
            let installable_bots = catalog
                .releases()
                .iter()
                .map(|release| &release.facts)
                .filter(|facts| facts.admission == Admission::Allowed)
                .filter_map(|facts| catalog.bot_template_of(&facts.package_id, &facts.version))
                .count();
            assert_eq!(installable_bots, 24);
            let control = PackageId::parse("rox.control-package").unwrap();
            assert!(
                catalog.current_of(&control).is_none(),
                "control package must never load when allow_test_domain is false"
            );
        }

        let expired = BuiltinCatalog::from_repo_extensions_dir_at(
            &repo_extensions_dir(),
            CatalogLoadOptions {
                allow_test_domain: true,
                include_control: false,
                trust_roots_file: None,
            },
            expired_now(),
        );
        assert!(
            matches!(
                expired,
                Err(CatalogLoadError::Catalog(CatalogError::TrustFailed(
                    TrustFailure::Expired(_)
                )))
            ),
            "production-signed catalog must still enforce expiry even in local mode"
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
        std::fs::copy(dir.join("trust/roots.json"), tmp.join("trust/roots.json")).unwrap();
        std::fs::copy(
            dir.join("trust/test-trust-root.json"),
            tmp.join("trust/test-trust-root.json"),
        )
        .unwrap();

        let results = [valid_now(), expired_now()].map(|now| {
            BuiltinCatalog::from_repo_extensions_dir_at(
                &tmp,
                CatalogLoadOptions {
                    allow_test_domain: true,
                    include_control: false,
                    trust_roots_file: None,
                },
                now,
            )
        });
        let _ = std::fs::remove_dir_all(&tmp);
        for res in results {
            assert!(matches!(res, Err(CatalogLoadError::Catalog(_))));
        }
    }
}
