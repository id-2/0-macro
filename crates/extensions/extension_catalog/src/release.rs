//! Release records: build one from the package files and check it against the manifest, the
//! rebuilt archive and the index entry.
//!
//! A bundled release covers three roots, written relative to them as `web/...`, `server/...`
//! and `locale/...` (contract v0.1, resolved Q13). Moving a release into `previous/` therefore
//! does not change its content hash.

use std::fs;
use std::path::Path;

use crate::archive::{self, ArchiveLimits, SourceFile};
use crate::digest::{ContentHash, Sha256Hex, permissions_sha256};
use crate::error::CatalogError;
use crate::manifest_facts::ManifestFacts;
use crate::model::{
    ArchiveFacts, ArchiveFormat, PackageListing, ReleaseEntry, ReleaseRecord, SCHEMA_VERSION,
};

/// A release record and the archive bytes it describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedRelease {
    /// Goes to `extensions/releases/<id>/<version>/release.json`.
    pub record: ReleaseRecord,
    /// Build output; never committed.
    pub archive: Vec<u8>,
}

/// Reads every regular file under `dir` as `<prefix>/<relative path>`. A symbolic link, socket
/// or other special file fails the collection.
pub fn collect_tree(prefix: &str, dir: &Path) -> Result<Vec<SourceFile>, CatalogError> {
    let mut files = Vec::new();
    collect_into(prefix, dir, &mut files)?;
    Ok(files)
}

fn collect_into(prefix: &str, dir: &Path, files: &mut Vec<SourceFile>) -> Result<(), CatalogError> {
    let io_error =
        |err: std::io::Error| CatalogError::Internal(format!("{}: {err}", dir.display()));

    for item in fs::read_dir(dir).map_err(io_error)? {
        let item = item.map_err(io_error)?;
        let name = item.file_name().into_string().map_err(|_| {
            CatalogError::ArchiveUnsafe(format!("non UTF-8 name in {}", dir.display()))
        })?;
        let release_path = format!("{prefix}/{name}");

        // `symlink_metadata` does not follow links, so a link is seen as a link.
        let file_type = item
            .path()
            .symlink_metadata()
            .map_err(io_error)?
            .file_type();

        if file_type.is_dir() {
            collect_into(&release_path, &item.path(), files)?;
        } else if file_type.is_file() {
            let bytes = fs::read(item.path()).map_err(io_error)?;
            files.push(SourceFile::new(release_path, bytes));
        } else {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "`{release_path}` is a link or special file"
            )));
        }
    }

    Ok(())
}

/// Builds the record and the deterministic archive. The archive is inspected after packing, so
/// a record never describes an archive the client would refuse.
pub fn pack_release(
    manifest: &ManifestFacts,
    mut files: Vec<SourceFile>,
    limits: &ArchiveLimits,
) -> Result<PackedRelease, CatalogError> {
    files.sort_by(|left, right| left.entry.path.as_bytes().cmp(right.entry.path.as_bytes()));

    for file in &files {
        archive::validate_relative_path(&file.entry.path, limits)?;
    }

    let bytes = archive::pack(&files)?;
    let entries: Vec<_> = files.iter().map(|file| file.entry.clone()).collect();

    let inspected = archive::inspect(&bytes, limits)?;
    if inspected != entries {
        return Err(CatalogError::IntegrityFailed(
            "packed archive does not list the collected files".to_owned(),
        ));
    }

    let permissions = manifest.sorted_permissions();
    let record = ReleaseRecord {
        schema_version: SCHEMA_VERSION,
        id: manifest.id.clone(),
        version: manifest.version.clone(),
        publisher_id: manifest.publisher.id.clone(),
        content_hash: ContentHash::of_files(&entries),
        archive: ArchiveFacts {
            format: ArchiveFormat::TarGz,
            sha256: Sha256Hex::digest(&bytes),
            size: bytes.len() as u64,
            unpacked_size: entries.iter().map(|entry| entry.size).sum(),
            file_count: entries.len() as u64,
        },
        files: entries,
        compatibility: manifest.compatibility.clone(),
        platforms: manifest.platforms.clone(),
        execution: manifest.execution.kind,
        permissions_sha256: permissions_sha256(&permissions),
        permissions,
        dependencies: manifest.dependencies.clone(),
    };

    Ok(PackedRelease {
        record,
        archive: bytes,
    })
}

/// Checks a committed record against the manifest it claims to describe. Returns every finding.
pub fn check_record_against_manifest(
    record: &ReleaseRecord,
    manifest: &ManifestFacts,
) -> Vec<CatalogError> {
    let mut findings = Vec::new();
    let label = format!("{}@{}", record.id, record.version);

    if record.content_hash.is_placeholder() {
        findings.push(CatalogError::IntegrityFailed(format!(
            "{label}: release.json holds the placeholder content hash; run `cargo x extensions pack {}`",
            record.id
        )));
    }

    let identity_pairs = [
        ("id", &record.id, &manifest.id),
        ("version", &record.version, &manifest.version),
        ("publisher.id", &record.publisher_id, &manifest.publisher.id),
    ];
    for (field, in_record, in_manifest) in identity_pairs {
        if in_record != in_manifest {
            findings.push(CatalogError::IdentityConflict(format!(
                "{label}: {field} is `{in_record}` in release.json and `{in_manifest}` in the manifest"
            )));
        }
    }

    let publisher_prefix = format!("{}.", manifest.publisher.id);
    if !manifest.id.starts_with(&publisher_prefix) {
        findings.push(CatalogError::IdentityConflict(format!(
            "{label}: ID does not start with the publisher ID `{}`",
            manifest.publisher.id
        )));
    }

    if let Err(err) = validate_package_id(&record.id) {
        findings.push(err);
    }

    if semver::Version::parse(&record.version).is_err() {
        findings.push(CatalogError::SchemaInvalid(format!(
            "{label}: version is not semver"
        )));
    }

    let mismatched_fields = [
        (
            "compatibility",
            record.compatibility != manifest.compatibility,
        ),
        ("platforms", record.platforms != manifest.platforms),
        ("execution", record.execution != manifest.execution.kind),
        (
            "permissions",
            record.permissions != manifest.sorted_permissions(),
        ),
        ("dependencies", record.dependencies != manifest.dependencies),
    ];
    for (field, differs) in mismatched_fields {
        if differs {
            findings.push(CatalogError::GeneratedStale(format!(
                "{label}: {field} in release.json differs from the manifest"
            )));
        }
    }

    if record.permissions_sha256 != permissions_sha256(&record.permissions) {
        findings.push(CatalogError::IntegrityFailed(format!(
            "{label}: permissionsSha256 does not match permissions"
        )));
    }

    if !record.content_hash.is_placeholder() {
        findings.extend(check_file_list(record));
    }

    findings
}

// The file list must be sorted and unique, and its content hash, size and count must match the
// record.
fn check_file_list(record: &ReleaseRecord) -> Vec<CatalogError> {
    let mut findings = Vec::new();
    let label = format!("{}@{}", record.id, record.version);

    let sorted_unique = record
        .files
        .windows(2)
        .all(|pair| pair[0].path.as_bytes() < pair[1].path.as_bytes());
    if !sorted_unique {
        findings.push(CatalogError::SchemaInvalid(format!(
            "{label}: files are not sorted by path or not unique"
        )));
    }

    if ContentHash::of_files(&record.files) != record.content_hash {
        findings.push(CatalogError::IntegrityFailed(format!(
            "{label}: contentHash does not match the file list"
        )));
    }

    let unpacked: u64 = record.files.iter().map(|file| file.size).sum();
    if unpacked != record.archive.unpacked_size
        || record.files.len() as u64 != record.archive.file_count
    {
        findings.push(CatalogError::IntegrityFailed(format!(
            "{label}: archive sizes do not match the file list"
        )));
    }

    findings
}

/// Checks archive bytes against a record: size and SHA-256 first, then a safe inspection whose
/// file list must equal the record's.
pub fn check_archive_against_record(
    bytes: &[u8],
    record: &ReleaseRecord,
    limits: &ArchiveLimits,
) -> Result<(), CatalogError> {
    let label = format!("{}@{}", record.id, record.version);

    if bytes.len() as u64 != record.archive.size {
        return Err(CatalogError::IntegrityFailed(format!(
            "{label}: archive has {} bytes, release.json says {}",
            bytes.len(),
            record.archive.size
        )));
    }

    if Sha256Hex::digest(bytes) != record.archive.sha256 {
        return Err(CatalogError::IntegrityFailed(format!(
            "{label}: archive SHA-256 differs from release.json"
        )));
    }

    let files = archive::inspect(bytes, limits)?;
    if files != record.files {
        return Err(CatalogError::IntegrityFailed(format!(
            "{label}: archive files differ from release.json"
        )));
    }

    Ok(())
}

/// Checks an index entry against the committed record of the same release.
pub fn check_index_entry_against_record(
    entry: &ReleaseEntry,
    record: &ReleaseRecord,
) -> Vec<CatalogError> {
    let label = format!("{}@{}", record.id, record.version);
    let mismatched_fields = [
        ("contentHash", entry.content_hash != record.content_hash),
        ("version", entry.version != record.version),
        ("compatibility", entry.compatibility != record.compatibility),
        ("platforms", entry.platforms != record.platforms),
        ("execution", entry.execution != record.execution),
        ("permissions", entry.permissions != record.permissions),
        (
            "permissionsSha256",
            entry.permissions_sha256 != record.permissions_sha256,
        ),
    ];

    mismatched_fields
        .into_iter()
        .filter(|(_, differs)| *differs)
        .map(|(field, _)| {
            CatalogError::IntegrityFailed(format!(
                "{label}: index {field} differs from release.json"
            ))
        })
        .collect()
}

/// Checks a listing against the manifest: same ID, publisher, source and licence.
pub fn check_listing_against_manifest(
    listing: &PackageListing,
    manifest: &ManifestFacts,
) -> Vec<CatalogError> {
    let mut findings = Vec::new();

    if listing.id != manifest.id || listing.publisher.id != manifest.publisher.id {
        findings.push(CatalogError::IdentityConflict(format!(
            "listing `{}` of publisher `{}` does not match manifest `{}` of publisher `{}`",
            listing.id, listing.publisher.id, manifest.id, manifest.publisher.id
        )));
    }

    if listing.source != manifest.source || listing.license != manifest.license {
        findings.push(CatalogError::IdentityConflict(format!(
            "listing `{}`: source or license differs from the manifest",
            listing.id
        )));
    }

    // People find a bot by the card's category, so the card must show the template's.
    if manifest.bot_template.is_some() && listing.card.categories != manifest.display.categories {
        findings.push(CatalogError::SchemaInvalid(format!(
            "listing `{}`: categories differ from the bot template's",
            listing.id
        )));
    }

    for locale in ["en", "ru"] {
        if !listing.card.locales.contains_key(locale) {
            findings.push(CatalogError::SchemaInvalid(format!(
                "listing `{}`: card lacks locale `{locale}`",
                listing.id
            )));
        }
    }

    findings
}

/// Package ID rule of the manifest: `^[a-z][a-z0-9-]{0,30}[a-z0-9](\.[a-z][a-z0-9-]{0,30}[a-z0-9]){1,2}$`.
/// ASCII only, so two IDs never differ by script, case or normalization.
pub fn validate_package_id(id: &str) -> Result<(), CatalogError> {
    let valid_part = |part: &str| {
        let bytes = part.as_bytes();
        let (Some(first), Some(last)) = (bytes.first(), bytes.last()) else {
            return false;
        };

        (2..=32).contains(&bytes.len())
            && first.is_ascii_lowercase()
            && (last.is_ascii_lowercase() || last.is_ascii_digit())
            && bytes
                .iter()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    };

    let parts: Vec<&str> = id.split('.').collect();
    if (2..=3).contains(&parts.len()) && parts.iter().all(|part| valid_part(part)) {
        Ok(())
    } else {
        Err(CatalogError::SchemaInvalid(format!(
            "package ID `{}` does not match <publisher>.<name> or <publisher>.<group>.<name> in ASCII lower case",
            id.escape_debug()
        )))
    }
}
