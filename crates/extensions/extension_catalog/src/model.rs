//! Wire types of the catalog documents (contract v0.1, section 12). These Rust types are the
//! source of truth: `extensions/schemas/` is generated from them. Field names are camelCase and
//! unknown members are rejected at every level.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::digest::{ContentHash, FileEntry, Sha256Hex};

/// The only `schemaVersion` of every catalog document in format 1.
pub const SCHEMA_VERSION: u32 = 1;

/// Who approved a document. A build accepts only the domains compiled into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TrustDomain {
    /// Approved by a curator with a production key.
    Production,
    /// Internal pre-release.
    Staging,
    /// Signed with a temporary key generated for one build. Never an approval.
    Test,
}

impl TrustDomain {
    /// Wire name, also part of the signed message.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Staging => "staging",
            Self::Test => "test",
        }
    }
}

/// `extensions/index/index.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Index {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Permanent ID of the catalog.
    pub catalog_id: String,
    /// Domain of the signing key.
    pub trust_domain: TrustDomain,
    /// Grows by exactly 1 on every publication.
    pub sequence: u64,
    /// Generation time.
    pub generated_at: DateTime<Utc>,
    /// After this time new installs and updates stop.
    pub expires_at: DateTime<Utc>,
    /// SHA-256 of the bytes of the index with `sequence - 1`; null for sequence 1.
    pub previous_sha256: Option<Sha256Hex>,
    /// Every package, sorted by `id`.
    pub packages: Vec<PackageEntry>,
}

/// One package of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageEntry {
    /// `<publisher>.<name>`.
    pub id: String,
    /// Publisher bound to the ID.
    pub publisher: Publisher,
    /// Where the code comes from. Display and audit only.
    pub source: Source,
    /// SPDX expression.
    pub license: String,
    /// Localized catalog card.
    pub card: Card,
    /// Every release ever published, highest version first. A release never leaves the index.
    pub releases: Vec<ReleaseEntry>,
}

/// Publisher of a package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Publisher {
    /// Equals the part of the package ID before the dot.
    pub id: String,
    /// Display name.
    pub name: String,
}

/// Origin of a package, same shape as the manifest field `source`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    /// Origin kind.
    pub kind: SourceKind,
    /// Required for `adaptation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
}

/// Origin kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    /// Written for Rox.
    Original,
    /// Adapted from an upstream project.
    Adaptation,
    /// Re-implemented without copying upstream code.
    CleanRoom,
}

/// Upstream pin of an adaptation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Upstream {
    /// Repository URL.
    pub repository: String,
    /// 40 hex digits.
    pub commit: String,
    /// Directory inside the upstream repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// SPDX expression of the upstream code.
    pub license: String,
}

/// Localized catalog card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Card {
    /// Card text per locale; `en` and `ru` are required.
    pub locales: BTreeMap<String, CardText>,
    /// Name from the shared Rox icon set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// At most 4 categories.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
}

/// Card text of one locale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardText {
    /// At most 60 characters.
    pub name: String,
    /// At most 200 characters.
    pub summary: String,
}

/// One immutable release in the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseEntry {
    /// Semver.
    pub version: String,
    /// Changes only from `published` to `revoked`.
    pub state: ReleaseState,
    /// Publication time.
    pub published_at: DateTime<Utc>,
    /// Content hash of the bundled release.
    pub content_hash: ContentHash,
    /// Same ranges as the manifest.
    pub compatibility: Compatibility,
    /// Platforms of the manifest.
    pub platforms: Vec<Platform>,
    /// Execution kind of the manifest.
    pub execution: ExecutionKind,
    /// Sorted capability names.
    pub permissions: Vec<String>,
    /// SHA-256 of the sorted capability names joined with LF.
    pub permissions_sha256: Sha256Hex,
    /// Each dependency resolved to one release of this index.
    pub dependencies: Vec<ResolvedDependency>,
    /// The curator approval that admitted this release.
    pub decision: Decision,
    /// Present exactly when `state` is `revoked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation: Option<Revocation>,
}

/// Release state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseState {
    /// Admitted.
    Published,
    /// Withdrawn; never re-admitted.
    Revoked,
}

/// `{ rox, sdk }`, each `{ min, below }`, plus the optional `manifestFormat`
/// and `requires`. A release without them serializes exactly as before, so a
/// signed index stays byte-identical.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compatibility {
    /// Rox version range (4-part `RoxVersion`).
    pub rox: VersionRange,
    /// SDK semver range.
    pub sdk: VersionRange,
    /// Manifest format; absent means 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_format: Option<u32>,
    /// Host features the release needs, such as `documentProvider`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

/// `min <= v < below`. The catalog copies the bounds; `extension_manifest` owns their meaning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VersionRange {
    /// Inclusive lower bound.
    pub min: String,
    /// Exclusive upper bound.
    pub below: String,
}

/// Platform of a release.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    /// Browser.
    Web,
    /// Tauri desktop.
    Desktop,
    /// iOS.
    Ios,
    /// Android.
    Android,
}

/// Execution kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionKind {
    /// First-party code built into the Rox build.
    Bundled,
    /// Data only.
    Declarative,
}

/// A dependency resolved to one exact release of the same index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedDependency {
    /// Package ID.
    pub id: String,
    /// Range from the manifest.
    pub version: VersionRange,
    /// The version the client installs. It never re-resolves the range.
    pub resolved: String,
    /// Content hash of the resolved release.
    pub content_hash: ContentHash,
}

/// Curator approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Decision {
    /// Role identifier, never a personal name.
    pub curator: String,
    /// Decision time.
    pub decided_at: DateTime<Utc>,
    /// SHA-256 of the evidence file for this content hash.
    pub evidence_sha256: Sha256Hex,
}

/// Why and how a release was withdrawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Revocation {
    /// Reason code.
    pub reason: RevocationReason,
    /// What the host does.
    pub action: RevocationAction,
    /// Revocation time.
    pub revoked_at: DateTime<Utc>,
    /// Version the host offers as the fix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_in: Option<String>,
    /// Localized text for the owner notification.
    pub advisory: Advisory,
}

/// Revocation reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RevocationReason {
    /// Security defect.
    Security,
    /// Loses user data.
    DataLoss,
    /// Licence problem.
    License,
    /// Does not work.
    Malfunction,
    /// Publisher asked for it.
    PublisherRequest,
    /// Policy violation.
    Policy,
}

/// Revocation action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RevocationAction {
    /// No new installs or updates to this version.
    BlockInstall,
    /// Also disabled at the next start of every profile.
    DisableOnLaunch,
    /// Also deactivated in running sessions when the list arrives.
    DisableNow,
}

/// Advisory text, `en` and `ru`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Advisory {
    /// English.
    pub en: String,
    /// Russian.
    pub ru: String,
}

/// `extensions/index/revocations.json`: a second signed document that expires sooner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevocationList {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Same catalog as the index.
    pub catalog_id: String,
    /// Same domain as the index.
    pub trust_domain: TrustDomain,
    /// Grows by 1 on every change.
    pub sequence: u64,
    /// Generation time.
    pub generated_at: DateTime<Utc>,
    /// After this time the catalog is stale.
    pub expires_at: DateTime<Utc>,
    /// Never shrinks.
    pub entries: Vec<RevocationEntry>,
}

/// One revoked release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevocationEntry {
    /// Package ID.
    pub id: String,
    /// Version.
    pub version: String,
    /// Content hash of the revoked release.
    pub content_hash: ContentHash,
    /// Same record as in the index.
    pub revocation: Revocation,
}

/// Detached signature file (`index.json.sig`, `revocations.json.sig`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignatureEnvelope {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Which document kind the signatures cover.
    pub context: SignatureContext,
    /// Domain of the signing keys.
    pub trust_domain: TrustDomain,
    /// Catalog of the document.
    pub catalog_id: String,
    /// Sequence of the document.
    pub sequence: u64,
    /// SHA-256 of the exact bytes of the signed file.
    pub signed_sha256: Sha256Hex,
    /// 1 to 4 signatures; two during a key rotation.
    pub signatures: Vec<SignatureEntry>,
}

/// Domain separation: the context is the first line of the signed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SignatureContext {
    /// The index.
    #[serde(rename = "rox-extension-index/v1")]
    Index,
    /// The revocation list.
    #[serde(rename = "rox-extension-revocations/v1")]
    Revocations,
}

impl SignatureContext {
    /// Wire name, also the first line of the signed message.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Index => "rox-extension-index/v1",
            Self::Revocations => "rox-extension-revocations/v1",
        }
    }
}

/// One signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignatureEntry {
    /// First 16 hex digits of the SHA-256 of the raw public key.
    pub key_id: String,
    /// Always `ed25519`.
    pub algorithm: SignatureAlgorithm,
    /// Base64 of the 64 signature bytes.
    pub signature: String,
}

/// Signature algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SignatureAlgorithm {
    /// Ed25519 through `ed25519-dalek`.
    #[serde(rename = "ed25519")]
    Ed25519,
}

/// `extensions/trust/roots.json`: public keys only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustRoots {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Keys of the `production` and `staging` domains.
    pub keys: Vec<TrustRoot>,
}

/// One public key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustRoot {
    /// First 16 hex digits of the SHA-256 of the raw public key.
    pub key_id: String,
    /// Always `ed25519`.
    pub algorithm: SignatureAlgorithm,
    /// Base64 of the 32 public key bytes.
    pub public_key: String,
    /// Catalog this key signs for.
    pub catalog_id: String,
    /// Domain of this key. `roots.json` never holds a `test` key.
    pub trust_domain: TrustDomain,
    /// Lifecycle state.
    pub status: KeyStatus,
    /// Start of validity.
    pub not_before: DateTime<Utc>,
    /// End of validity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_after: Option<DateTime<Utc>>,
}

/// Key lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum KeyStatus {
    /// Signs and verifies.
    Active,
    /// Verifies during a rotation.
    Retiring,
    /// Verifies nothing.
    Revoked,
}

/// `extensions/releases/<id>/<version>/release.json`, written by `pack`, immutable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReleaseRecord {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Package ID from the manifest.
    pub id: String,
    /// Version from the manifest.
    pub version: String,
    /// `publisher.id` from the manifest.
    pub publisher_id: String,
    /// Content hash of `files`.
    pub content_hash: ContentHash,
    /// Every regular file, sorted by path bytes.
    pub files: Vec<FileEntry>,
    /// The deterministic archive CI rebuilds and compares.
    pub archive: ArchiveFacts,
    /// From the manifest.
    pub compatibility: Compatibility,
    /// From the manifest.
    pub platforms: Vec<Platform>,
    /// From the manifest.
    pub execution: ExecutionKind,
    /// Sorted capability names from the manifest.
    pub permissions: Vec<String>,
    /// SHA-256 of `permissions` joined with LF.
    pub permissions_sha256: Sha256Hex,
    /// Declared dependencies from the manifest; `publish` resolves them.
    pub dependencies: Vec<DeclaredDependency>,
}

/// Archive facts of a release record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveFacts {
    /// Always `tar.gz`.
    pub format: ArchiveFormat,
    /// SHA-256 of the archive bytes.
    pub sha256: Sha256Hex,
    /// Archive bytes.
    pub size: u64,
    /// Sum of the file sizes.
    pub unpacked_size: u64,
    /// Number of regular files.
    pub file_count: u64,
}

/// Archive container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ArchiveFormat {
    /// Deterministic ustar inside gzip.
    #[serde(rename = "tar.gz")]
    TarGz,
}

/// A dependency as the manifest declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclaredDependency {
    /// Package ID.
    pub id: String,
    /// Accepted range.
    pub version: VersionRange,
    /// An optional dependency may stay unresolved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
}

/// `extensions/catalog/listings/<id>.json`: the package-level facts of the index that the
/// manifest does not hold (publisher display name, card text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageListing {
    /// Always [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Package ID.
    pub id: String,
    /// Must match the manifest's `publisher.id`.
    pub publisher: Publisher,
    /// Must match the manifest.
    pub source: Source,
    /// Must match the manifest.
    pub license: String,
    /// Card text for the catalog.
    pub card: Card,
}
