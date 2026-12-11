//! Verification of the signed index and revocation list, history rules between two indexes, and
//! the enable gate the management service runs.
//!
//! Client order: byte cap, signature and trust, schema, envelope fields, sequence and chain,
//! expiry, structure, history. A failure anywhere leaves the last verified documents in place.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};

use crate::canonical::from_json;
use crate::digest::{ContentHash, Sha256Hex, permissions_sha256};
use crate::error::{CatalogError, TrustFailure, trust};
use crate::model::{
    Index, PackageEntry, ReleaseEntry, ReleaseState, RevocationList, SCHEMA_VERSION,
    SignatureContext, SignatureEnvelope, TrustDomain,
};
use crate::release::validate_package_id;
use crate::signature::{TrustAnchor, verify_envelope};

/// Byte cap checked before parsing a catalog document.
pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

/// What a verifier knows before it reads a new document.
pub struct VerifyContext<'a> {
    /// Public keys of this build.
    pub anchors: &'a [TrustAnchor],
    /// Domains compiled into this build. A production build lists only `Production`.
    pub accepted_domains: &'a [TrustDomain],
    /// Local clock.
    pub now: DateTime<Utc>,
    /// Highest sequence verified so far, or the sequence of the index embedded in the build.
    pub min_sequence: u64,
    /// Last verified index, for the hash chain, the history rules and the clock floor.
    pub previous: Option<PreviousIndex<'a>>,
}

/// The last verified index and its exact bytes.
#[derive(Clone, Copy)]
pub struct PreviousIndex<'a> {
    /// File bytes.
    pub bytes: &'a [u8],
    /// Parsed document.
    pub index: &'a Index,
}

impl VerifyContext<'_> {
    // A clock set back must not extend an expired document, so the time check uses the later of
    // the local clock and the newest verified `generatedAt`.
    fn effective_now(&self) -> DateTime<Utc> {
        match &self.previous {
            Some(previous) => self.now.max(previous.index.generated_at),
            None => self.now,
        }
    }
}

/// Verifies `index.json` with its envelope. Returns the parsed index or the first failure in
/// client order.
pub fn verify_signed_index(
    bytes: &[u8],
    envelope: &SignatureEnvelope,
    context: &VerifyContext<'_>,
) -> Result<Index, CatalogError> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(trust(TrustFailure::DocumentTooLarge {
            limit: MAX_DOCUMENT_BYTES,
        }));
    }

    verify_envelope(
        bytes,
        envelope,
        SignatureContext::Index,
        context.anchors,
        context.accepted_domains,
        context.now,
    )?;

    let index: Index = from_json(bytes, "index.json")?;
    compare_envelope(
        envelope,
        index.trust_domain,
        &index.catalog_id,
        index.sequence,
    )?;

    if index.sequence < context.min_sequence {
        return Err(trust(TrustFailure::SequenceRollback {
            found: index.sequence,
            minimum: context.min_sequence,
        }));
    }

    if let Some(previous) = &context.previous {
        check_chain(previous, &index)?;
    }

    if index.expires_at <= context.effective_now() {
        return Err(trust(TrustFailure::Expired(index.expires_at.to_rfc3339())));
    }

    let mut findings = check_index_structure(&index);
    if let Some(previous) = &context.previous {
        findings.extend(check_history(previous.index, &index));
    }

    match lowest_exit_code(findings) {
        Some(first) => Err(first),
        None => Ok(index),
    }
}

/// Verifies `revocations.json` with its envelope against the verified index of the same catalog.
pub fn verify_signed_revocations(
    bytes: &[u8],
    envelope: &SignatureEnvelope,
    index: &Index,
    context: &VerifyContext<'_>,
    min_sequence: u64,
) -> Result<RevocationList, CatalogError> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(trust(TrustFailure::DocumentTooLarge {
            limit: MAX_DOCUMENT_BYTES,
        }));
    }

    verify_envelope(
        bytes,
        envelope,
        SignatureContext::Revocations,
        context.anchors,
        context.accepted_domains,
        context.now,
    )?;

    let list: RevocationList = from_json(bytes, "revocations.json")?;
    compare_envelope(envelope, list.trust_domain, &list.catalog_id, list.sequence)?;

    if list.trust_domain != index.trust_domain || list.catalog_id != index.catalog_id {
        return Err(trust(TrustFailure::EnvelopeMismatch(
            "catalog or domain of revocations.json and index.json".to_owned(),
        )));
    }

    if list.sequence < min_sequence {
        return Err(trust(TrustFailure::SequenceRollback {
            found: list.sequence,
            minimum: min_sequence,
        }));
    }

    if list.expires_at <= context.effective_now() {
        return Err(trust(TrustFailure::Expired(list.expires_at.to_rfc3339())));
    }

    match lowest_exit_code(check_revocations_against_index(&list, index)) {
        Some(first) => Err(first),
        None => Ok(list),
    }
}

fn compare_envelope(
    envelope: &SignatureEnvelope,
    trust_domain: TrustDomain,
    catalog_id: &str,
    sequence: u64,
) -> Result<(), CatalogError> {
    let mismatched = [
        ("trustDomain", envelope.trust_domain != trust_domain),
        ("catalogId", envelope.catalog_id != catalog_id),
        ("sequence", envelope.sequence != sequence),
    ];

    match mismatched.into_iter().find(|(_, differs)| *differs) {
        Some((field, _)) => Err(trust(TrustFailure::EnvelopeMismatch(field.to_owned()))),
        None => Ok(()),
    }
}

// Same catalog, a sequence that grows, and a previousSha256 that names the stored previous index
// when the new one is its direct successor.
fn check_chain(previous: &PreviousIndex<'_>, index: &Index) -> Result<(), CatalogError> {
    if previous.index.catalog_id != index.catalog_id
        || previous.index.trust_domain != index.trust_domain
    {
        return Err(trust(TrustFailure::EnvelopeMismatch(
            "catalog or domain of the previous index".to_owned(),
        )));
    }

    if index.sequence < previous.index.sequence {
        return Err(trust(TrustFailure::SequenceRollback {
            found: index.sequence,
            minimum: previous.index.sequence,
        }));
    }

    // The same sequence is accepted only with the same bytes; anything else is a fork.
    if index.sequence == previous.index.sequence {
        if index == previous.index {
            return Ok(());
        }
        return Err(trust(TrustFailure::BrokenChain));
    }

    let is_successor = index.sequence == previous.index.sequence + 1;
    if is_successor && index.previous_sha256.as_ref() != Some(&Sha256Hex::digest(previous.bytes)) {
        return Err(trust(TrustFailure::BrokenChain));
    }

    Ok(())
}

/// Structural rules of one index: schema version, IDs, versions, uniqueness, revocation shape,
/// permission digests, dependency resolution, placeholders outside the test domain.
pub fn check_index_structure(index: &Index) -> Vec<CatalogError> {
    let mut findings = Vec::new();

    if index.schema_version != SCHEMA_VERSION {
        findings.push(CatalogError::SchemaInvalid(
            "index: schemaVersion must be 1".to_owned(),
        ));
    }

    if index.sequence == 0 {
        findings.push(CatalogError::SchemaInvalid(
            "index: sequence starts at 1".to_owned(),
        ));
    }

    if (index.sequence == 1) != index.previous_sha256.is_none() {
        findings.push(CatalogError::SchemaInvalid(
            "index: previousSha256 is null exactly when sequence is 1".to_owned(),
        ));
    }

    if index.expires_at <= index.generated_at {
        findings.push(CatalogError::SchemaInvalid(
            "index: expiresAt must follow generatedAt".to_owned(),
        ));
    }

    let mut package_ids = BTreeSet::new();
    for package in &index.packages {
        if !package_ids.insert(package.id.as_str()) {
            findings.push(CatalogError::IdentityConflict(format!(
                "duplicate package `{}`",
                package.id
            )));
        }
        findings.extend(check_package(index, package));
    }

    findings
}

fn check_package(index: &Index, package: &PackageEntry) -> Vec<CatalogError> {
    let mut findings = Vec::new();

    if let Err(err) = validate_package_id(&package.id) {
        findings.push(err);
    }

    if !package
        .id
        .starts_with(&format!("{}.", package.publisher.id))
    {
        findings.push(CatalogError::IdentityConflict(format!(
            "package `{}` does not start with publisher `{}`",
            package.id, package.publisher.id
        )));
    }

    for locale in ["en", "ru"] {
        if !package.card.locales.contains_key(locale) {
            findings.push(CatalogError::SchemaInvalid(format!(
                "package `{}`: card lacks `{locale}`",
                package.id
            )));
        }
    }

    if package.releases.is_empty() {
        findings.push(CatalogError::SchemaInvalid(format!(
            "package `{}` has no release",
            package.id
        )));
    }

    let mut versions = BTreeSet::new();
    for release in &package.releases {
        let label = format!("{}@{}", package.id, release.version);

        if !versions.insert(release.version.as_str()) {
            findings.push(CatalogError::IdentityConflict(format!(
                "duplicate release {label}"
            )));
        }

        if semver::Version::parse(&release.version).is_err() {
            findings.push(CatalogError::SchemaInvalid(format!(
                "{label}: version is not semver"
            )));
        }

        let revoked = release.state == ReleaseState::Revoked;
        if revoked != release.revocation.is_some() {
            findings.push(CatalogError::SchemaInvalid(format!(
                "{label}: revocation is present exactly when state is revoked"
            )));
        }

        let sorted = release.permissions.windows(2).all(|pair| pair[0] < pair[1]);
        if !sorted || release.permissions_sha256 != permissions_sha256(&release.permissions) {
            findings.push(CatalogError::IntegrityFailed(format!(
                "{label}: permissions are not sorted or permissionsSha256 differs"
            )));
        }

        if release.content_hash.is_placeholder() && index.trust_domain != TrustDomain::Test {
            findings.push(CatalogError::IntegrityFailed(format!(
                "{label}: placeholder content hash in a {} index",
                index.trust_domain.as_str()
            )));
        }

        findings.extend(check_dependencies(index, &label, release));
    }

    findings
}

// Every dependency names a release of this same index with the recorded hash, inside its range,
// and not revoked.
fn check_dependencies(index: &Index, label: &str, release: &ReleaseEntry) -> Vec<CatalogError> {
    let mut findings = Vec::new();

    for dependency in &release.dependencies {
        let target = find_release(index, &dependency.id, &dependency.resolved);

        let Some(target) = target else {
            findings.push(CatalogError::IdentityConflict(format!(
                "{label}: dependency {}@{} is not in the index",
                dependency.id, dependency.resolved
            )));
            continue;
        };

        if target.content_hash != dependency.content_hash {
            findings.push(CatalogError::IdentityConflict(format!(
                "{label}: dependency {}@{} names another content hash",
                dependency.id, dependency.resolved
            )));
        }

        if target.state == ReleaseState::Revoked {
            findings.push(CatalogError::IdentityConflict(format!(
                "{label}: dependency {}@{} is revoked",
                dependency.id, dependency.resolved
            )));
        }

        if !version_in_range(
            &dependency.resolved,
            &dependency.version.min,
            &dependency.version.below,
        ) {
            findings.push(CatalogError::IdentityConflict(format!(
                "{label}: dependency {}@{} is outside its range",
                dependency.id, dependency.resolved
            )));
        }
    }

    findings
}

/// `min <= version < below` for semver strings. False when any of them does not parse.
pub fn version_in_range(version: &str, min: &str, below: &str) -> bool {
    let parsed = (
        semver::Version::parse(version),
        semver::Version::parse(min),
        semver::Version::parse(below),
    );

    match parsed {
        (Ok(version), Ok(min), Ok(below)) => min <= version && version < below,
        _ => false,
    }
}

/// Finds one release by ID and version.
pub fn find_release<'a>(index: &'a Index, id: &str, version: &str) -> Option<&'a ReleaseEntry> {
    index
        .packages
        .iter()
        .find(|package| package.id == id)
        .and_then(|package| {
            package
                .releases
                .iter()
                .find(|release| release.version == version)
        })
}

/// History rules between a previous and a next index of the same catalog: no release disappears,
/// no hash or field of a release changes, and state only moves from `published` to `revoked`.
/// One exception: a release whose content hash is still the placeholder may be filled once.
pub fn check_history(previous: &Index, next: &Index) -> Vec<CatalogError> {
    let mut findings = Vec::new();

    for package in &previous.packages {
        for old in &package.releases {
            let label = format!("{}@{}", package.id, old.version);

            let Some(new) = find_release(next, &package.id, &old.version) else {
                findings.push(CatalogError::ImmutabilityViolation(format!(
                    "{label} disappeared"
                )));
                continue;
            };

            if old.state == ReleaseState::Revoked && new.state == ReleaseState::Published {
                findings.push(CatalogError::RevocationConflict(format!(
                    "{label}: revocation undone"
                )));
                continue;
            }

            if old.revocation.is_some() && old.revocation != new.revocation {
                findings.push(CatalogError::RevocationConflict(format!(
                    "{label}: revocation record changed"
                )));
            }

            let filling_placeholder =
                old.content_hash.is_placeholder() && !new.content_hash.is_placeholder();
            if filling_placeholder {
                continue;
            }

            let mut old_fields = old.clone();
            let mut new_fields = new.clone();
            old_fields.state = ReleaseState::Published;
            new_fields.state = ReleaseState::Published;
            old_fields.revocation = None;
            new_fields.revocation = None;

            if old_fields != new_fields {
                findings.push(CatalogError::ImmutabilityViolation(format!(
                    "{label} changed after publication"
                )));
            }
        }
    }

    findings
}

/// Every revocation entry names a release of the index with the same hash, and that release is
/// revoked with the same record. Entries are unique.
pub fn check_revocations_against_index(list: &RevocationList, index: &Index) -> Vec<CatalogError> {
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();

    if list.schema_version != SCHEMA_VERSION {
        findings.push(CatalogError::SchemaInvalid(
            "revocations: schemaVersion must be 1".to_owned(),
        ));
    }

    for entry in &list.entries {
        let label = format!("{}@{}", entry.id, entry.version);

        if !seen.insert((entry.id.as_str(), entry.version.as_str())) {
            findings.push(CatalogError::RevocationConflict(format!(
                "{label} is listed twice"
            )));
        }

        match find_release(index, &entry.id, &entry.version) {
            None => findings.push(CatalogError::RevocationConflict(format!(
                "{label} is not in the index"
            ))),
            Some(release) => {
                let consistent = release.content_hash == entry.content_hash
                    && release.state == ReleaseState::Revoked
                    && release.revocation.as_ref() == Some(&entry.revocation);

                if !consistent {
                    findings.push(CatalogError::RevocationConflict(format!(
                        "{label}: the index entry is not revoked with the same hash and record"
                    )));
                }
            }
        }
    }

    findings
}

/// The class with the lowest exit code wins, as in the CLI.
pub fn lowest_exit_code(findings: Vec<CatalogError>) -> Option<CatalogError> {
    findings.into_iter().min_by_key(CatalogError::exit_code)
}

/// Why the management service refuses to enable a release (contract v0.1, section 12, gate).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnableRefusal {
    /// A document is expired.
    #[error("catalog_stale")]
    CatalogStale,
    /// The release is not in the index.
    #[error("release_unknown")]
    ReleaseUnknown,
    /// The release is revoked in the index or the revocation list.
    #[error("release_revoked")]
    ReleaseRevoked,
    /// The index hash is the placeholder or does not equal the bundled hash.
    #[error("release_not_bundled")]
    ReleaseNotBundled,
}

/// Gate for one `(id, version)` against verified documents. Platform and compatibility checks
/// belong to the service, which knows the running build.
pub fn check_enable<'a>(
    index: &'a Index,
    revocations: &RevocationList,
    id: &str,
    version: &str,
    bundled_content_hash: &ContentHash,
    now: DateTime<Utc>,
) -> Result<&'a ReleaseEntry, EnableRefusal> {
    if index.expires_at <= now || revocations.expires_at <= now {
        return Err(EnableRefusal::CatalogStale);
    }

    let release = find_release(index, id, version).ok_or(EnableRefusal::ReleaseUnknown)?;

    let listed_as_revoked = revocations
        .entries
        .iter()
        .any(|entry| entry.id == id && entry.version == version);
    if release.state == ReleaseState::Revoked || listed_as_revoked {
        return Err(EnableRefusal::ReleaseRevoked);
    }

    if release.content_hash.is_placeholder() || &release.content_hash != bundled_content_hash {
        return Err(EnableRefusal::ReleaseNotBundled);
    }

    Ok(release)
}
