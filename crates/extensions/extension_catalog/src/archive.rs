//! Deterministic release archive and its safe inspection.
//!
//! Packing writes ustar entries sorted by path with mode 0644, mtime 0, uid 0 and gid 0 inside a
//! gzip stream with mtime 0, so two packs of the same files give the same bytes.
//!
//! Inspection never writes to disk. It streams the archive, accepts only regular files and
//! directories, validates every path, and stops at the byte, file and depth limits before it
//! reads past them. A link, device, FIFO, sparse file or extended header fails the archive.

use std::collections::BTreeSet;
use std::io::{self, Read, Write};

use flate2::Compression;
use flate2::GzBuilder;
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use tar::{EntryType, Header};

use crate::digest::{FileEntry, Sha256Hex};
use crate::error::CatalogError;

/// Hard caps applied before and during inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveLimits {
    /// Archive bytes.
    pub max_archive_bytes: u64,
    /// Sum of all file sizes.
    pub max_unpacked_bytes: u64,
    /// Number of regular files.
    pub max_files: u64,
    /// Bytes of one path.
    pub max_path_bytes: usize,
    /// Segments of one path.
    pub max_path_depth: usize,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 32 * 1024 * 1024,
            max_unpacked_bytes: 128 * 1024 * 1024,
            max_files: 4096,
            max_path_bytes: 240,
            max_path_depth: 16,
        }
    }
}

/// One file to pack: its entry and the bytes the entry was computed from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    /// Path, size and digest.
    pub entry: FileEntry,
    /// File bytes, read once so the packed bytes are the hashed bytes.
    pub bytes: Vec<u8>,
}

impl SourceFile {
    /// Builds the entry from the bytes.
    pub fn new(path: String, bytes: Vec<u8>) -> Self {
        let entry = FileEntry {
            path,
            size: bytes.len() as u64,
            sha256: Sha256Hex::digest(&bytes),
        };

        Self { entry, bytes }
    }
}

/// Validates a release path: POSIX relative, UTF-8, only normal segments, no backslash, NUL or
/// control character, within the byte and depth limits.
pub fn validate_relative_path(path: &str, limits: &ArchiveLimits) -> Result<(), CatalogError> {
    let unsafe_path =
        |rule: &str| CatalogError::ArchiveUnsafe(format!("path `{}`: {rule}", path.escape_debug()));

    if path.is_empty() {
        return Err(unsafe_path("empty"));
    }

    if path.len() > limits.max_path_bytes {
        return Err(unsafe_path("too long"));
    }

    if path.starts_with('/') {
        return Err(unsafe_path("absolute"));
    }

    if path.chars().any(|c| c == '\\' || c.is_control()) {
        return Err(unsafe_path("backslash or control character"));
    }

    let segments: Vec<&str> = path.split('/').collect();
    if segments.len() > limits.max_path_depth {
        return Err(unsafe_path("too deep"));
    }

    for segment in segments {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(unsafe_path("empty, dot or dot-dot segment"));
        }

        // A drive prefix such as `C:` turns a relative path absolute on Windows.
        if segment.contains(':') {
            return Err(unsafe_path("colon in segment"));
        }
    }

    Ok(())
}

/// Packs `files` (sorted by path bytes) into the deterministic archive.
pub fn pack(files: &[SourceFile]) -> Result<Vec<u8>, CatalogError> {
    let io_error = |err: io::Error| CatalogError::Internal(format!("pack: {err}"));

    let gzip = GzBuilder::new()
        .mtime(0)
        .operating_system(255)
        .write(Vec::new(), Compression::best());
    let mut builder = tar::Builder::new(gzip);

    for file in files {
        let mut header = Header::new_ustar();
        header.set_path(&file.entry.path).map_err(|err| {
            CatalogError::ArchiveUnsafe(format!("path `{}`: {err}", file.entry.path))
        })?;
        header.set_size(file.entry.size);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_uid(0);
        header.set_gid(0);
        header.set_entry_type(EntryType::Regular);
        header.set_cksum();

        builder
            .append(&header, file.bytes.as_slice())
            .map_err(io_error)?;
    }

    let gzip = builder.into_inner().map_err(io_error)?;
    let mut archive = gzip.finish().map_err(io_error)?;
    archive.flush().map_err(io_error)?;

    Ok(archive)
}

/// Streams `bytes` and returns the file list sorted by path bytes. Fails on the first unsafe
/// entry or exceeded limit.
pub fn inspect(bytes: &[u8], limits: &ArchiveLimits) -> Result<Vec<FileEntry>, CatalogError> {
    if bytes.len() as u64 > limits.max_archive_bytes {
        return Err(CatalogError::ArchiveUnsafe(format!(
            "archive has {} bytes, the limit is {}",
            bytes.len(),
            limits.max_archive_bytes
        )));
    }

    // The decompressed tar stream holds 512-byte headers, file data padded to 512 bytes and two
    // end blocks. The cap stops a decompression bomb even before the per-file size checks run.
    let stream_cap = limits.max_unpacked_bytes + (limits.max_files + 4) * 1024;
    let decoder = GzDecoder::new(bytes).take(stream_cap);
    let mut archive = tar::Archive::new(decoder);

    let unreadable =
        |err: io::Error| CatalogError::ArchiveUnsafe(format!("unreadable archive: {err}"));
    let entries = archive.entries().map_err(unreadable)?.raw(true);

    let mut files = Vec::new();
    let mut folded_paths = BTreeSet::new();
    let mut unpacked_total: u64 = 0;

    for entry in entries {
        let mut entry = entry.map_err(unreadable)?;
        let entry_type = entry.header().entry_type();

        let path_bytes = entry.path_bytes().into_owned();
        let path = String::from_utf8(path_bytes)
            .map_err(|_| CatalogError::ArchiveUnsafe("path is not UTF-8".to_owned()))?;

        if entry_type == EntryType::Directory {
            validate_relative_path(path.trim_end_matches('/'), limits)?;
            continue;
        }

        if entry_type != EntryType::Regular {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "entry `{}` has type {:?}; only regular files and directories are allowed",
                path.escape_debug(),
                entry_type
            )));
        }

        validate_relative_path(&path, limits)?;

        // Two entries for one path, or paths equal after case folding, would let one file
        // shadow another on a case-insensitive file system.
        if !folded_paths.insert(path.to_lowercase()) {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "duplicate or case-colliding path `{path}`"
            )));
        }

        if files.len() as u64 >= limits.max_files {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "more than {} files",
                limits.max_files
            )));
        }

        let declared_size = entry.header().size().map_err(unreadable)?;
        unpacked_total = unpacked_total.saturating_add(declared_size);
        if unpacked_total > limits.max_unpacked_bytes {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "unpacked size exceeds {} bytes",
                limits.max_unpacked_bytes
            )));
        }

        let mut hasher = Sha256::new();
        let copied =
            io::copy(&mut (&mut entry).take(declared_size + 1), &mut hasher).map_err(unreadable)?;
        if copied != declared_size {
            return Err(CatalogError::ArchiveUnsafe(format!(
                "entry `{path}` holds {copied} bytes, its header says {declared_size}"
            )));
        }

        files.push(FileEntry {
            path,
            size: declared_size,
            sha256: Sha256Hex::try_from(hex::encode(hasher.finalize()))?,
        });
    }

    files.sort_by(|left, right| left.path.as_bytes().cmp(right.path.as_bytes()));

    Ok(files)
}
