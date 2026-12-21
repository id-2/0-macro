//! Pure transforms that produce the next index and revocation list. The CLI writes their output;
//! signing is a separate step. Each transform checks its result as a client would and returns
//! every finding instead of a partial document.

use chrono::{DateTime, TimeDelta, Utc};

use crate::digest::Sha256Hex;
use crate::error::CatalogError;
use crate::model::{
    Decision, Index, PackageEntry, PackageListing, ReleaseEntry, ReleaseRecord, ReleaseState,
    ResolvedDependency, Revocation, RevocationEntry, RevocationList, SCHEMA_VERSION, TrustDomain,
};
use crate::verify::{
    check_history, check_index_structure, check_revocations_against_index, version_in_range,
};

/// One release to admit.
pub struct PublishInput<'a> {
    /// Committed `release.json`.
    pub record: &'a ReleaseRecord,
    /// Committed listing of the package.
    pub listing: &'a PackageListing,
    /// Curator approval.
    pub decision: Decision,
}

/// The previous index and its exact bytes, when one exists.
pub struct PreviousDocument<'a, T> {
    /// File bytes.
    pub bytes: &'a [u8],
    /// Parsed document.
    pub document: &'a T,
}

// Written by hand: the derive would demand `T: Copy`, but only the references are copied.
impl<T> Clone for PreviousDocument<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for PreviousDocument<'_, T> {}

/// Catalog identity used when no previous index exists.
#[derive(Debug, Clone)]
pub struct CatalogIdentity {
    /// Permanent catalog ID.
    pub catalog_id: String,
    /// Domain of the key that will sign.
    pub trust_domain: TrustDomain,
}

/// Result of [`publish`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishOutcome {
    /// The next index, or the previous one unchanged.
    pub index: Index,
    /// False when every input was already published with the same content: nothing to write.
    pub changed: bool,
}

/// Admits releases into the index. Repeating the same inputs changes nothing.
pub fn publish(
    previous: Option<PreviousDocument<'_, Index>>,
    identity: &CatalogIdentity,
    inputs: &[PublishInput<'_>],
    now: DateTime<Utc>,
    validity: TimeDelta,
) -> Result<PublishOutcome, Vec<CatalogError>> {
    let mut packages = previous
        .map(|previous| previous.document.packages.clone())
        .unwrap_or_default();
    let mut findings = Vec::new();
    let mut admitted = Vec::new();

    for input in inputs {
        match admit(&mut packages, input, now) {
            Ok(true) => admitted.push(input.record),
            Ok(false) => {}
            Err(err) => findings.push(err),
        }
    }

    // Dependencies resolve after every input is in place, so two packages published together
    // can depend on each other's new releases. A release published earlier keeps its resolved
    // dependencies: they are part of the immutable entry.
    let snapshot = packages.clone();
    for record in admitted {
        if let Err(err) = resolve_dependencies(&mut packages, &snapshot, record) {
            findings.push(err);
        }
    }

    if !findings.is_empty() {
        return Err(findings);
    }

    packages.sort_by(|left, right| left.id.cmp(&right.id));

    if let Some(previous) = previous
        && previous.document.packages == packages
    {
        return Ok(PublishOutcome {
            index: previous.document.clone(),
            changed: false,
        });
    }

    let index = next_index(previous, identity, packages, now, validity);
    let mut findings = check_index_structure(&index);
    if let Some(previous) = previous {
        findings.extend(check_history(previous.document, &index));
    }

    if findings.is_empty() {
        Ok(PublishOutcome {
            index,
            changed: true,
        })
    } else {
        Err(findings)
    }
}

fn next_index(
    previous: Option<PreviousDocument<'_, Index>>,
    identity: &CatalogIdentity,
    packages: Vec<PackageEntry>,
    now: DateTime<Utc>,
    validity: TimeDelta,
) -> Index {
    let (catalog_id, trust_domain, sequence, previous_sha256) = match previous {
        Some(previous) => (
            previous.document.catalog_id.clone(),
            previous.document.trust_domain,
            previous.document.sequence + 1,
            Some(Sha256Hex::digest(previous.bytes)),
        ),
        None => (identity.catalog_id.clone(), identity.trust_domain, 1, None),
    };

    Index {
        schema_version: SCHEMA_VERSION,
        catalog_id,
        trust_domain,
        sequence,
        generated_at: now,
        expires_at: now + validity,
        previous_sha256,
        packages,
    }
}

// Inserts or confirms one release and returns true when the index entry is new. Package-level
// card text may change; IDs, publisher and the fields of an existing release may not, except a
// placeholder hash that is filled once.
fn admit(
    packages: &mut Vec<PackageEntry>,
    input: &PublishInput<'_>,
    now: DateTime<Utc>,
) -> Result<bool, CatalogError> {
    let record = input.record;
    let listing = input.listing;
    let label = format!("{}@{}", record.id, record.version);

    if listing.id != record.id || listing.publisher.id != record.publisher_id {
        return Err(CatalogError::IdentityConflict(format!(
            "{label}: listing `{}` of publisher `{}` does not match release.json",
            listing.id, listing.publisher.id
        )));
    }

    if record.content_hash.is_placeholder() {
        return Err(CatalogError::IntegrityFailed(format!(
            "{label}: release.json holds the placeholder hash; run `pack` first"
        )));
    }

    let position = packages.iter().position(|package| package.id == record.id);
    let package = match position {
        Some(position) => &mut packages[position],
        None => {
            packages.push(PackageEntry {
                id: listing.id.clone(),
                publisher: listing.publisher.clone(),
                source: listing.source.clone(),
                license: listing.license.clone(),
                card: listing.card.clone(),
                releases: Vec::new(),
            });
            let last = packages.len() - 1;
            &mut packages[last]
        }
    };

    if package.publisher.id != listing.publisher.id {
        return Err(CatalogError::IdentityConflict(format!(
            "{label}: package is bound to publisher `{}`",
            package.publisher.id
        )));
    }

    package.publisher.name = listing.publisher.name.clone();
    package.source = listing.source.clone();
    package.license = listing.license.clone();
    package.card = listing.card.clone();

    let existing = package
        .releases
        .iter_mut()
        .find(|release| release.version == record.version);
    match existing {
        Some(release) if release.content_hash == record.content_hash => Ok(false),
        Some(release)
            if release.content_hash.is_placeholder()
                && release.state == ReleaseState::Published =>
        {
            *release = release_entry(record, input.decision.clone(), now);
            Ok(true)
        }
        Some(_) => Err(CatalogError::ImmutabilityViolation(format!(
            "{label} is published with another content hash; publish a new version"
        ))),
        None => {
            package
                .releases
                .push(release_entry(record, input.decision.clone(), now));
            sort_releases(&mut package.releases);
            Ok(true)
        }
    }
}

fn release_entry(record: &ReleaseRecord, decision: Decision, now: DateTime<Utc>) -> ReleaseEntry {
    ReleaseEntry {
        version: record.version.clone(),
        state: ReleaseState::Published,
        published_at: now,
        content_hash: record.content_hash.clone(),
        compatibility: record.compatibility.clone(),
        platforms: record.platforms.clone(),
        execution: record.execution,
        permissions: record.permissions.clone(),
        permissions_sha256: record.permissions_sha256.clone(),
        dependencies: Vec::new(),
        decision,
        revocation: None,
    }
}

// Highest version first. Versions that do not parse sort last; the structure check reports them.
fn sort_releases(releases: &mut [ReleaseEntry]) {
    releases.sort_by(|left, right| {
        let left = semver::Version::parse(&left.version).ok();
        let right = semver::Version::parse(&right.version).ok();
        right.cmp(&left)
    });
}

// Resolves each declared dependency to the highest published release inside its range. The
// client installs `resolved` and never re-resolves the range.
fn resolve_dependencies(
    packages: &mut [PackageEntry],
    snapshot: &[PackageEntry],
    record: &ReleaseRecord,
) -> Result<(), CatalogError> {
    let mut resolved = Vec::new();

    for dependency in &record.dependencies {
        let target = snapshot
            .iter()
            .find(|package| package.id == dependency.id)
            .and_then(|package| {
                package.releases.iter().find(|release| {
                    release.state == ReleaseState::Published
                        && !release.content_hash.is_placeholder()
                        && version_in_range(
                            &release.version,
                            &dependency.version.min,
                            &dependency.version.below,
                        )
                })
            });

        match target {
            Some(target) => resolved.push(ResolvedDependency {
                id: dependency.id.clone(),
                version: dependency.version.clone(),
                resolved: target.version.clone(),
                content_hash: target.content_hash.clone(),
            }),
            None if dependency.optional => {}
            None => {
                return Err(CatalogError::IdentityConflict(format!(
                    "{}@{}: dependency `{}` has no published release in [{}, {})",
                    record.id,
                    record.version,
                    dependency.id,
                    dependency.version.min,
                    dependency.version.below
                )));
            }
        }
    }

    let release = packages
        .iter_mut()
        .find(|package| package.id == record.id)
        .and_then(|package| {
            package
                .releases
                .iter_mut()
                .find(|release| release.version == record.version)
        });

    if let Some(release) = release {
        release.dependencies = resolved;
    }

    Ok(())
}

/// An empty revocation list for a new catalog.
pub fn empty_revocations(
    identity: &CatalogIdentity,
    now: DateTime<Utc>,
    validity: TimeDelta,
) -> RevocationList {
    RevocationList {
        schema_version: SCHEMA_VERSION,
        catalog_id: identity.catalog_id.clone(),
        trust_domain: identity.trust_domain,
        sequence: 1,
        generated_at: now,
        expires_at: now + validity,
        entries: Vec::new(),
    }
}

/// Validity periods of the two documents.
#[derive(Debug, Clone, Copy)]
pub struct Validity {
    /// Index validity (proposed 30 days).
    pub index: TimeDelta,
    /// Revocation list validity (proposed 7 days).
    pub revocations: TimeDelta,
}

/// Revokes one published release: flips its state in the index and appends an entry to the
/// revocation list. Both documents get a new sequence.
pub fn revoke(
    index: PreviousDocument<'_, Index>,
    revocations: &RevocationList,
    id: &str,
    version: &str,
    revocation: Revocation,
    now: DateTime<Utc>,
    validity: Validity,
) -> Result<(Index, RevocationList), Vec<CatalogError>> {
    let label = format!("{id}@{version}");
    let mut packages = index.document.packages.clone();

    let release = packages
        .iter_mut()
        .find(|package| package.id == id)
        .and_then(|package| {
            package
                .releases
                .iter_mut()
                .find(|release| release.version == version)
        });

    let Some(release) = release else {
        return Err(vec![CatalogError::RevocationConflict(format!(
            "{label} is not in the index"
        ))]);
    };

    if release.state == ReleaseState::Revoked {
        return Err(vec![CatalogError::RevocationConflict(format!(
            "{label} is already revoked"
        ))]);
    }

    if let Some(fixed_in) = &revocation.fixed_in
        && semver::Version::parse(fixed_in).is_err()
    {
        return Err(vec![CatalogError::Usage(format!(
            "fixedIn `{fixed_in}` is not semver"
        ))]);
    }

    release.state = ReleaseState::Revoked;
    release.revocation = Some(revocation.clone());
    let content_hash = release.content_hash.clone();

    let next_index = Index {
        schema_version: SCHEMA_VERSION,
        catalog_id: index.document.catalog_id.clone(),
        trust_domain: index.document.trust_domain,
        sequence: index.document.sequence + 1,
        generated_at: now,
        expires_at: now + validity.index,
        previous_sha256: Some(Sha256Hex::digest(index.bytes)),
        packages,
    };

    let mut entries = revocations.entries.clone();
    entries.push(RevocationEntry {
        id: id.to_owned(),
        version: version.to_owned(),
        content_hash,
        revocation,
    });

    let next_list = RevocationList {
        schema_version: SCHEMA_VERSION,
        catalog_id: revocations.catalog_id.clone(),
        trust_domain: revocations.trust_domain,
        sequence: revocations.sequence + 1,
        generated_at: now,
        expires_at: now + validity.revocations,
        entries,
    };

    let mut findings = check_index_structure(&next_index);
    findings.extend(check_history(index.document, &next_index));
    findings.extend(check_revocations_against_index(&next_list, &next_index));

    if findings.is_empty() {
        Ok((next_index, next_list))
    } else {
        Err(findings)
    }
}
