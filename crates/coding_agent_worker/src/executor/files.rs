//! Scoped filesystem executor adapter (`files`, Contract §17.2; B11, B12).
//!
//! Enforces:
//! - Strict containment within the lease's canonical `PathPrefix`.
//! - Symlink escape prevention (both existing targets and symlinked intermediate
//!   directories, including dangling symlinks pointing outside `PathPrefix`).
//! - Optimistic revision-checked writes (`<mtime_ns>-<size>`; stale `if_revision`
//!   fails with `resource_busy`).
//! - No delete operation in v0.1.

use std::collections::HashMap;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use agent_runtime_protocol::domain::schema::executor::{
    ExecutorErrorCode, FileEntryInfo, FileEntryKind, FileSearchMatch, FilesRequest, FilesResponse,
    LeaseKey, MAX_EXECUTOR_CHUNK_BYTES,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

/// Maximum directory listing depth allowed by Contract §17.2.
const MAX_LIST_DEPTH: u8 = 3;

/// Maximum number of matches returned by `Search`.
const MAX_SEARCH_RESULTS: u32 = 500;

/// Maximum file size scanned during `Search` (2 MiB).
const MAX_SEARCH_FILE_BYTES: u64 = 2 * 1024 * 1024;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

#[derive(Debug, Default)]
struct PendingWrite {
    next_seq: u64,
    buffer: Vec<u8>,
}

/// Stateful filesystem adapter handling multi-chunk staged writes per lease.
#[derive(Debug, Default)]
pub struct FilesAdapter {
    pending_writes: HashMap<(LeaseKey, PathBuf), PendingWrite>,
}

impl FilesAdapter {
    /// Create a new scoped filesystem adapter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop any staged uncommitted writes belonging to `lease_key`.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        self.pending_writes.retain(|(key, _), _| key != lease_key);
    }

    /// Execute one filesystem request strictly within `prefix_root`.
    pub fn execute(
        &mut self,
        lease_key: &LeaseKey,
        prefix_root: &Path,
        request: FilesRequest,
    ) -> AdapterResult<FilesResponse> {
        let canonical_root = canonicalize_root(prefix_root)?;

        match request {
            FilesRequest::List { path, depth } => {
                if depth == 0 || depth > MAX_LIST_DEPTH {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        format!("list depth must be between 1 and {MAX_LIST_DEPTH}"),
                    ));
                }
                let target = resolve_confined_path(&canonical_root, &path, true)?;
                if !target.is_dir() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "list target is not a directory".to_owned(),
                    ));
                }
                let mut entries = Vec::new();
                collect_entries(&canonical_root, &target, depth, &mut entries)?;
                entries.sort_by(|a, b| a.name.cmp(&b.name));
                Ok(FilesResponse::Entries { entries })
            }
            FilesRequest::Stat { path } => {
                let target = resolve_confined_path(&canonical_root, &path, true)?;
                let meta = fs::symlink_metadata(&target).map_err(map_io_err)?;
                let entry = metadata_to_entry(&canonical_root, &target, &meta);
                Ok(FilesResponse::Stat { entry })
            }
            FilesRequest::Read {
                path,
                offset,
                length,
            } => {
                let bounded_len = (length as usize).min(MAX_EXECUTOR_CHUNK_BYTES);
                let target = resolve_confined_path(&canonical_root, &path, true)?;
                let meta = fs::metadata(&target).map_err(map_io_err)?;
                if !meta.is_file() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "read target is not a regular file".to_owned(),
                    ));
                }
                let revision = compute_revision(&meta);
                let mut file = fs::File::open(&target).map_err(map_io_err)?;
                file.seek(SeekFrom::Start(offset)).map_err(map_io_err)?;
                let mut buf = vec![0u8; bounded_len];
                let n = file.read(&mut buf).map_err(map_io_err)?;
                buf.truncate(n);
                let last = offset.saturating_add(n as u64) >= meta.len();
                Ok(FilesResponse::Chunk {
                    data_base64: BASE64.encode(&buf),
                    seq: 0,
                    last,
                    revision,
                })
            }
            FilesRequest::Write {
                path,
                chunk_base64,
                seq,
                last,
                if_revision,
            } => {
                let target = resolve_confined_path(&canonical_root, &path, false)?;
                let raw = BASE64.decode(chunk_base64.as_bytes()).map_err(|_| {
                    (
                        ExecutorErrorCode::InvalidInput,
                        "invalid base64 chunk".to_owned(),
                    )
                })?;
                if raw.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        format!("chunk exceeds {MAX_EXECUTOR_CHUNK_BYTES} bytes"),
                    ));
                }

                let key = (lease_key.clone(), target.clone());
                let staged = if seq == 0 {
                    let mut entry = PendingWrite::default();
                    entry.buffer.extend_from_slice(&raw);
                    entry.next_seq = 1;
                    self.pending_writes.insert(key.clone(), entry);
                    self.pending_writes.get(&key).expect("just inserted")
                } else {
                    let entry = self.pending_writes.get_mut(&key).ok_or_else(|| {
                        (
                            ExecutorErrorCode::InvalidInput,
                            "unexpected non-zero chunk seq without initial chunk".to_owned(),
                        )
                    })?;
                    if entry.next_seq != seq {
                        return Err((
                            ExecutorErrorCode::InvalidInput,
                            format!("expected chunk seq {}, got {seq}", entry.next_seq),
                        ));
                    }
                    entry.buffer.extend_from_slice(&raw);
                    entry.next_seq += 1;
                    self.pending_writes.get(&key).expect("present")
                };

                if !last {
                    return Ok(FilesResponse::Written {
                        revision: format!("pending-{}", staged.next_seq),
                    });
                }

                let completed = self
                    .pending_writes
                    .remove(&key)
                    .expect("staged write present");

                // Optimistic concurrency check before touching disk.
                if let Some(expected_rev) = if_revision {
                    match fs::metadata(&target) {
                        Ok(current_meta) => {
                            let actual_rev = compute_revision(&current_meta);
                            if actual_rev != expected_rev {
                                return Err((
                                    ExecutorErrorCode::ResourceBusy,
                                    format!(
                                        "revision mismatch: expected {expected_rev}, found {actual_rev}"
                                    ),
                                ));
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                            if !expected_rev.is_empty() && expected_rev != "none" {
                                return Err((
                                    ExecutorErrorCode::ResourceBusy,
                                    format!(
                                        "revision mismatch: expected {expected_rev}, file missing"
                                    ),
                                ));
                            }
                        }
                        Err(err) => return Err(map_io_err(err)),
                    }
                }

                // Re-verify parent confinement immediately before atomic write.
                let parent = target.parent().ok_or_else(|| {
                    (
                        ExecutorErrorCode::PermissionDenied,
                        "target path has no parent directory".to_owned(),
                    )
                })?;
                verify_existing_ancestor_confined(&canonical_root, parent)?;

                // Atomic write via sibling temporary file + rename.
                let tmp_name = format!(
                    ".rox-write-{}-{}.tmp",
                    lease_key.lease_id,
                    uuid::Uuid::new_v4()
                );
                let tmp_path = parent.join(tmp_name);
                {
                    let mut tmp_file = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&tmp_path)
                        .map_err(map_io_err)?;
                    tmp_file.write_all(&completed.buffer).map_err(map_io_err)?;
                    tmp_file.sync_all().map_err(map_io_err)?;
                }
                if let Err(err) = fs::rename(&tmp_path, &target) {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(map_io_err(err));
                }

                let new_meta = fs::metadata(&target).map_err(map_io_err)?;
                Ok(FilesResponse::Written {
                    revision: compute_revision(&new_meta),
                })
            }
            FilesRequest::Rename { from, to } => {
                let src = resolve_confined_path(&canonical_root, &from, true)?;
                let dst = resolve_confined_path(&canonical_root, &to, false)?;
                if src == canonical_root || dst == canonical_root {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "cannot rename the lease prefix root itself".to_owned(),
                    ));
                }
                fs::rename(&src, &dst).map_err(map_io_err)?;
                Ok(FilesResponse::Done)
            }
            FilesRequest::MakeDir { path } => {
                let target = resolve_confined_path(&canonical_root, &path, false)?;
                fs::create_dir_all(&target).map_err(map_io_err)?;
                // Verify post-creation canonical path still resides inside prefix.
                let created = fs::canonicalize(&target).map_err(map_io_err)?;
                if !created.starts_with(&canonical_root) {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "created directory escaped path prefix".to_owned(),
                    ));
                }
                Ok(FilesResponse::Done)
            }
            FilesRequest::Search {
                path,
                query,
                max_results,
            } => {
                if query.is_empty() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "search query must not be empty".to_owned(),
                    ));
                }
                let limit = max_results.clamp(1, MAX_SEARCH_RESULTS) as usize;
                let target = resolve_confined_path(&canonical_root, &path, true)?;
                let mut matches = Vec::new();
                search_confined(&canonical_root, &target, &query, limit, &mut matches)?;
                Ok(FilesResponse::Matches { matches })
            }
        }
    }
}

/// Compute Contract §17.2 optimistic revision string `<mtime_ns>-<size>`.
#[must_use]
pub fn compute_revision(meta: &Metadata) -> String {
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{mtime_ns}-{}", meta.len())
}

fn canonicalize_root(prefix_root: &Path) -> AdapterResult<PathBuf> {
    fs::canonicalize(prefix_root).map_err(|_| {
        (
            ExecutorErrorCode::PermissionDenied,
            "lease path prefix does not exist or is unreadable".to_owned(),
        )
    })
}

/// Resolve `requested` strictly inside `canonical_root`, blocking `..` escapes,
/// NUL bytes, and symlink escapes (including dangling symlinks).
pub fn resolve_confined_path(
    canonical_root: &Path,
    requested: &str,
    must_exist: bool,
) -> AdapterResult<PathBuf> {
    if requested.contains('\0') {
        return Err((
            ExecutorErrorCode::InvalidInput,
            "path contains NUL byte".to_owned(),
        ));
    }

    let req_path = Path::new(requested);
    let candidate = if req_path.is_absolute() {
        req_path.to_path_buf()
    } else if requested.is_empty() || requested == "." {
        canonical_root.to_path_buf()
    } else {
        canonical_root.join(req_path)
    };

    // Walk components lexically first and reject any `..` traversal above root.
    let mut normalized = PathBuf::new();
    for comp in candidate.components() {
        match comp {
            Component::Prefix(p) => normalized.push(p.as_os_str()),
            Component::RootDir => normalized.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "path traversal outside lease prefix".to_owned(),
                    ));
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }

    if !normalized.starts_with(canonical_root) {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "path is outside lease path prefix".to_owned(),
        ));
    }

    // Check every existing path prefix component for symlink escape.
    if normalized.exists() || fs::symlink_metadata(&normalized).is_ok() {
        // If the leaf itself is a symlink (even a dangling one), verify its resolved target.
        if let Ok(meta) = fs::symlink_metadata(&normalized)
            && meta.file_type().is_symlink()
        {
            match fs::canonicalize(&normalized) {
                Ok(real) if real.starts_with(canonical_root) => return Ok(real),
                _ => {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "symlink target escapes lease path prefix".to_owned(),
                    ));
                }
            }
        }
        let real = fs::canonicalize(&normalized).map_err(|_| {
            (
                ExecutorErrorCode::PermissionDenied,
                "path could not be canonicalized inside lease prefix".to_owned(),
            )
        })?;
        if !real.starts_with(canonical_root) {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "canonical path escapes lease path prefix".to_owned(),
            ));
        }
        return Ok(real);
    }

    if must_exist {
        return Err((
            ExecutorErrorCode::InvalidInput,
            "target path does not exist".to_owned(),
        ));
    }

    // For not-yet-existing paths (Write / Rename dst / MakeDir), find the deepest
    // existing ancestor, verify it canonicalizes inside `canonical_root`, and
    // append the remaining non-symlink leaf components.
    let mut missing_tail = Vec::new();
    let mut cursor = normalized.as_path();
    while !cursor.exists() && fs::symlink_metadata(cursor).is_err() {
        let Some(name) = cursor.file_name() else {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "no existing ancestor inside lease prefix".to_owned(),
            ));
        };
        missing_tail.push(name.to_os_string());
        cursor = cursor.parent().ok_or_else(|| {
            (
                ExecutorErrorCode::PermissionDenied,
                "no parent ancestor inside lease prefix".to_owned(),
            )
        })?;
    }

    let mut real = verify_existing_ancestor_confined(canonical_root, cursor)?;
    for part in missing_tail.into_iter().rev() {
        real.push(part);
    }
    if !real.starts_with(canonical_root) {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "resolved path escapes lease path prefix".to_owned(),
        ));
    }
    Ok(real)
}

fn verify_existing_ancestor_confined(
    canonical_root: &Path,
    ancestor: &Path,
) -> AdapterResult<PathBuf> {
    let real = fs::canonicalize(ancestor).map_err(|_| {
        (
            ExecutorErrorCode::PermissionDenied,
            "ancestor could not be canonicalized inside lease prefix".to_owned(),
        )
    })?;
    if !real.starts_with(canonical_root) {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "ancestor symlink escapes lease path prefix".to_owned(),
        ));
    }
    Ok(real)
}

fn collect_entries(
    canonical_root: &Path,
    dir: &Path,
    remaining_depth: u8,
    out: &mut Vec<FileEntryInfo>,
) -> AdapterResult<()> {
    if remaining_depth == 0 {
        return Ok(());
    }
    let read_dir = fs::read_dir(dir).map_err(map_io_err)?;
    for entry in read_dir {
        let entry = entry.map_err(map_io_err)?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(map_io_err)?;
        let is_symlink = meta.file_type().is_symlink();
        if is_symlink {
            // Never follow symlinks escaping the prefix; still skip escaping symlinks.
            if let Ok(resolved) = fs::canonicalize(&path)
                && !resolved.starts_with(canonical_root)
            {
                continue;
            }
        }
        out.push(metadata_to_entry(canonical_root, &path, &meta));
        if meta.is_dir() && !is_symlink && remaining_depth > 1 {
            collect_entries(canonical_root, &path, remaining_depth - 1, out)?;
        }
    }
    Ok(())
}

fn search_confined(
    canonical_root: &Path,
    path: &Path,
    query: &str,
    limit: usize,
    out: &mut Vec<FileSearchMatch>,
) -> AdapterResult<()> {
    if out.len() >= limit {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path).map_err(map_io_err)?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_file() {
        if meta.len() > MAX_SEARCH_FILE_BYTES {
            return Ok(());
        }
        let Ok(content) = fs::read_to_string(path) else {
            return Ok(());
        };
        let rel = path
            .strip_prefix(canonical_root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        for (idx, line) in content.lines().enumerate() {
            if line.contains(query) {
                out.push(FileSearchMatch {
                    path: rel.clone(),
                    line: (idx + 1) as u32,
                    text: line.chars().take(512).collect(),
                });
                if out.len() >= limit {
                    break;
                }
            }
        }
        return Ok(());
    }
    if meta.is_dir() {
        let mut children: Vec<PathBuf> = fs::read_dir(path)
            .map_err(map_io_err)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        children.sort();
        for child in children {
            if out.len() >= limit {
                break;
            }
            search_confined(canonical_root, &child, query, limit, out)?;
        }
    }
    Ok(())
}

fn metadata_to_entry(canonical_root: &Path, path: &Path, meta: &Metadata) -> FileEntryInfo {
    let rel = path
        .strip_prefix(canonical_root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let kind = if meta.file_type().is_symlink() {
        FileEntryKind::Symlink
    } else if meta.is_dir() {
        FileEntryKind::Directory
    } else {
        FileEntryKind::File
    };
    let modified_at_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    FileEntryInfo {
        name: rel,
        kind,
        size: if kind == FileEntryKind::Directory {
            0
        } else {
            meta.len()
        },
        modified_at_ms,
        revision: compute_revision(meta),
    }
}

fn map_io_err(err: std::io::Error) -> (ExecutorErrorCode, String) {
    match err.kind() {
        std::io::ErrorKind::PermissionDenied => {
            (ExecutorErrorCode::PermissionDenied, err.to_string())
        }
        std::io::ErrorKind::NotFound => (ExecutorErrorCode::InvalidInput, err.to_string()),
        _ => (ExecutorErrorCode::HostUnavailable, err.to_string()),
    }
}
