//! In-place local directory indexer and incremental watcher for Rox Knowledge Base.
//!
//! Scans external directories read-only without copying files, recording relative and
//! canonical external file paths, modification timestamps, SHA-256 digests, and extracted
//! text for Markdown, plain text, HTML, JSON, CSV, and source-code files, while producing
//! deterministic `Added`, `Modified`, and `Removed` deltas across re-scans and watcher events.

#[cfg(test)]
mod test;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{
    CaptureSourceKind, CapturedKnowledgeItem, KbCaptureError, normalize_markdown,
    strip_html_to_text,
};

/// Default maximum byte size read for synchronous text extraction per indexed file (10 MiB).
pub const DEFAULT_MAX_INDEX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// Default cap on indexed files per directory root.
pub const DEFAULT_MAX_INDEX_FILES: usize = 10_000;

const IGNORED_DIRECTORY_NAMES: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".next",
    ".cache",
    ".turbo",
    "node_modules",
    "target",
    "dist",
    "__pycache__",
];

const IGNORED_FILE_NAMES: &[&str] = &[".DS_Store", "Thumbs.db"];

/// Configuration controlling in-place local folder scanning and text extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIndexConfig {
    /// Maximum file size (in bytes) eligible for synchronous text extraction.
    pub max_file_bytes: u64,
    /// Maximum number of files indexed under a single directory root.
    pub max_files: usize,
    /// Whether to index metadata and hashes of non-text binary files (with empty `extracted_text`).
    pub include_binary_metadata: bool,
}

impl Default for LocalIndexConfig {
    fn default() -> Self {
        Self {
            max_file_bytes: DEFAULT_MAX_INDEX_FILE_BYTES,
            max_files: DEFAULT_MAX_INDEX_FILES,
            include_binary_metadata: true,
        }
    }
}

/// Metadata, SHA-256 digest, and extracted searchable text for a single external file indexed in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedLocalFile {
    /// Forward-slash relative path inside the indexed root directory.
    pub relative_path: String,
    /// Canonical absolute path on the local filesystem (never copied).
    pub external_path: String,
    /// Base filename.
    pub file_name: String,
    /// Normalized lowercase file extension (`md`, `txt`, `html`, `json`, `csv`, `rs`, `ts`, etc.).
    pub file_type: String,
    /// File size in bytes.
    pub byte_size: u64,
    /// Modification timestamp in Unix epoch milliseconds.
    pub mtime_ms: u64,
    /// Lowercase hex SHA-256 digest of the file's raw bytes.
    pub content_sha256: String,
    /// Extracted UTF-8 searchable text (empty for binary or oversized files).
    pub extracted_text: String,
}

impl IndexedLocalFile {
    /// Convert this indexed local file entry into a [`CapturedKnowledgeItem`] for KB ingestion.
    pub fn to_captured_item(&self) -> CapturedKnowledgeItem {
        let mut tags = vec!["local-index".to_string()];
        if !self.file_type.is_empty() {
            tags.push(self.file_type.clone());
        }
        let body = if self.extracted_text.trim().is_empty() {
            format!(
                "# {}\n\n- **Indexed Path:** `{}`\n- **SHA-256:** `{}`\n- **Bytes:** {}",
                self.file_name, self.relative_path, self.content_sha256, self.byte_size
            )
        } else {
            self.extracted_text.clone()
        };
        let mut item = CapturedKnowledgeItem::new(
            CaptureSourceKind::LocalIndex,
            self.relative_path.clone(),
            format!("file://{}", self.external_path),
            self.file_name.clone(),
            None,
            None,
            tags,
            body,
        );
        item.content_sha256 = self.content_sha256.clone();
        item
    }
}

/// Complete point-in-time snapshot of an indexed local directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIndexSnapshot {
    /// Canonical root directory path on disk.
    pub root_path: PathBuf,
    /// Deterministic map of `relative_path -> IndexedLocalFile`.
    pub files: BTreeMap<String, IndexedLocalFile>,
    /// Unix timestamp (milliseconds) when this scan completed.
    pub scanned_at_ms: u64,
    /// Whether the scan saw every file. `false` when it stopped at
    /// [`LocalIndexConfig::max_files`] or could not read something: a file missing from
    /// `files` may then still exist.
    #[serde(default)]
    pub complete: bool,
}

/// Kind of incremental filesystem change detected between two scans or on a watcher event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalIndexDeltaKind {
    /// New file appeared in the indexed folder.
    Added,
    /// Existing file's content SHA-256 changed.
    Modified,
    /// Previously indexed file was deleted or moved out of the folder.
    Removed,
}

/// A single incremental change (`Added`, `Modified`, or `Removed`) for Knowledge Base synchronization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIndexDelta {
    /// Change classification.
    pub kind: LocalIndexDeltaKind,
    /// Forward-slash relative path within the indexed folder.
    pub relative_path: String,
    /// Canonical absolute path on the local filesystem.
    pub external_path: String,
    /// Previous SHA-256 digest when `kind` is `Modified` or `Removed`.
    pub previous_sha256: Option<String>,
    /// Current indexed file metadata and extracted text (`Some` for `Added` and `Modified`, `None` for `Removed`).
    pub file: Option<IndexedLocalFile>,
}

/// Output of scanning or rescanning an external local folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIndexScanReport {
    /// Updated snapshot reflecting the directory's current state.
    pub snapshot: LocalIndexSnapshot,
    /// Ordered deltas relative to the prior snapshot (all `Added` on initial scan).
    pub deltas: Vec<LocalIndexDelta>,
}

/// Scan `root` in place (without copying files) and compute `Added` / `Modified` / `Removed`
/// deltas relative to `previous`.
///
/// A previously indexed file is `Removed` only when the filesystem says it is gone, never because
/// this scan stopped early or could not read it. A root that turns up empty is an error, since a
/// disconnected disk leaves an empty folder behind.
pub fn rescan_directory(
    root: &Path,
    previous: Option<&LocalIndexSnapshot>,
    config: &LocalIndexConfig,
) -> Result<LocalIndexScanReport, KbCaptureError> {
    let canonical_root = fs::canonicalize(root)?;
    if !canonical_root.is_dir() {
        return Err(KbCaptureError::Io(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            format!("path is not a directory: {}", canonical_root.display()),
        )));
    }

    let scanned_at_ms = now_epoch_ms();
    let mut current_files = BTreeMap::new();
    let complete = walk_directory_in_place(
        &canonical_root,
        fs::read_dir(&canonical_root)?,
        previous,
        config,
        &mut current_files,
    );
    if let Some(prev) = previous {
        retain_unconfirmed(&canonical_root, prev, &mut current_files);
        // Checked last, so a disk disconnected during the scan is noticed too.
        if prev
            .files
            .keys()
            .any(|rel| !current_files.contains_key(rel))
        {
            ensure_root_available(&canonical_root)?;
        }
    }

    let deltas = diff_snapshots(previous, &canonical_root, &current_files);
    let snapshot = LocalIndexSnapshot {
        root_path: canonical_root,
        files: current_files,
        scanned_at_ms,
        complete,
    };

    Ok(LocalIndexScanReport { snapshot, deltas })
}

/// Stateful in-place local folder index supporting full rescans and targeted path watcher events.
#[derive(Debug, Clone)]
pub struct LocalFolderIndex {
    snapshot: LocalIndexSnapshot,
    config: LocalIndexConfig,
}

impl LocalFolderIndex {
    /// Perform the initial in-place scan of `root`, returning the stateful index and initial `Added` deltas.
    pub fn scan_initial(
        root: impl AsRef<Path>,
        config: LocalIndexConfig,
    ) -> Result<(Self, Vec<LocalIndexDelta>), KbCaptureError> {
        let report = rescan_directory(root.as_ref(), None, &config)?;
        Ok((
            Self {
                snapshot: report.snapshot,
                config,
            },
            report.deltas,
        ))
    }

    /// Borrow the latest directory snapshot.
    pub fn snapshot(&self) -> &LocalIndexSnapshot {
        &self.snapshot
    }

    /// Canonical root directory tracked by this index.
    pub fn root_path(&self) -> &Path {
        &self.snapshot.root_path
    }

    /// Rescan the directory in place, update the internal snapshot, and return incremental deltas.
    pub fn rescan(&mut self) -> Result<Vec<LocalIndexDelta>, KbCaptureError> {
        let report =
            rescan_directory(&self.snapshot.root_path, Some(&self.snapshot), &self.config)?;
        self.snapshot = report.snapshot;
        Ok(report.deltas)
    }

    /// Process targeted filesystem watcher path events incrementally without walking unchanged subtrees.
    ///
    /// Discard the index after an error: it may hold part of the batch.
    pub fn apply_paths_event(
        &mut self,
        changed_paths: &[PathBuf],
    ) -> Result<Vec<LocalIndexDelta>, KbCaptureError> {
        let root = self.snapshot.root_path.clone();
        let indexed_before = self.snapshot.files.len();
        let mut deltas = Vec::new();
        let mut touched_rel_paths = BTreeSet::new();

        for raw_path in changed_paths {
            let resolved = if raw_path.is_absolute() {
                raw_path.clone()
            } else {
                root.join(raw_path)
            };

            let canonical_target = canonicalize_allowing_missing(&resolved);
            let Ok(rel) = canonical_target.strip_prefix(&root) else {
                continue;
            };
            if should_ignore_relative(rel) {
                continue;
            }

            if canonical_target.is_dir() {
                // A directory event (e.g. folder rename/paste) delegates to rescan so nested files are picked up.
                deltas.extend(self.rescan()?);
                return Ok(deltas);
            }

            let rel_key = to_forward_slash_path(rel);
            if rel_key.is_empty() || !touched_rel_paths.insert(rel_key.clone()) {
                continue;
            }

            match fs::symlink_metadata(&canonical_target) {
                Ok(meta) if meta.file_type().is_symlink() => continue,
                Ok(meta) if meta.is_file() => {
                    if self.snapshot.files.len() >= self.config.max_files
                        && !self.snapshot.files.contains_key(&rel_key)
                    {
                        self.snapshot.complete = false;
                        continue;
                    }
                    let indexed =
                        match index_single_file(&canonical_target, &rel_key, &meta, &self.config) {
                            Ok(Some(indexed)) => indexed,
                            Ok(None) => continue,
                            Err(_) => {
                                self.snapshot.complete = false;
                                continue;
                            }
                        };
                    match self.snapshot.files.get(&rel_key) {
                        None => {
                            let ext_path = indexed.external_path.clone();
                            self.snapshot.files.insert(rel_key.clone(), indexed.clone());
                            deltas.push(LocalIndexDelta {
                                kind: LocalIndexDeltaKind::Added,
                                relative_path: rel_key,
                                external_path: ext_path,
                                previous_sha256: None,
                                file: Some(indexed),
                            });
                        }
                        Some(prev) if prev.content_sha256 != indexed.content_sha256 => {
                            let prev_sha = prev.content_sha256.clone();
                            let ext_path = indexed.external_path.clone();
                            self.snapshot.files.insert(rel_key.clone(), indexed.clone());
                            deltas.push(LocalIndexDelta {
                                kind: LocalIndexDeltaKind::Modified,
                                relative_path: rel_key,
                                external_path: ext_path,
                                previous_sha256: Some(prev_sha),
                                file: Some(indexed),
                            });
                        }
                        Some(_) => {
                            self.snapshot.files.insert(rel_key, indexed);
                        }
                    }
                }
                Err(_) if !is_gone(&canonical_target) => continue,
                _ => {
                    if let Some(removed) = self.snapshot.files.remove(&rel_key) {
                        deltas.push(LocalIndexDelta {
                            kind: LocalIndexDeltaKind::Removed,
                            relative_path: rel_key,
                            external_path: removed.external_path,
                            previous_sha256: Some(removed.content_sha256),
                            file: None,
                        });
                    } else {
                        let prefix = format!("{rel_key}/");
                        let child_keys: Vec<String> = self
                            .snapshot
                            .files
                            .keys()
                            .filter(|k| k.starts_with(&prefix))
                            .cloned()
                            .collect();
                        for child_key in child_keys {
                            if touched_rel_paths.insert(child_key.clone())
                                && let Some(removed) = self.snapshot.files.remove(&child_key)
                            {
                                deltas.push(LocalIndexDelta {
                                    kind: LocalIndexDeltaKind::Removed,
                                    relative_path: child_key,
                                    external_path: removed.external_path,
                                    previous_sha256: Some(removed.content_sha256),
                                    file: None,
                                });
                            }
                        }
                    }
                }
            }
        }

        // The watcher naming the only file is enough to believe that it was deleted.
        if indexed_before > 1
            && deltas
                .iter()
                .any(|delta| delta.kind == LocalIndexDeltaKind::Removed)
        {
            ensure_root_available(&root)?;
        }

        self.snapshot.scanned_at_ms = now_epoch_ms();
        Ok(deltas)
    }
}

/// Whether `path` is known not to exist, as opposed to being unreadable right now.
fn is_gone(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => !meta.is_file(),
        Err(err) => matches!(
            err.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
        ),
    }
}

/// Keep every previously indexed file that this scan missed but the filesystem still has.
fn retain_unconfirmed(
    root: &Path,
    previous: &LocalIndexSnapshot,
    current: &mut BTreeMap<String, IndexedLocalFile>,
) {
    // On a case-insensitive filesystem the old spelling of a renamed file still resolves.
    let respelled: BTreeSet<String> = current.keys().map(|rel| rel.to_lowercase()).collect();
    for (rel, file) in &previous.files {
        if !current.contains_key(rel)
            && !respelled.contains(&rel.to_lowercase())
            && !is_gone(&root.join(rel))
        {
            current.insert(rel.clone(), file.clone());
        }
    }
}

/// Fail when the folder is missing or holds nothing but hidden and system files: its disk is more
/// likely disconnected than every file deleted.
fn ensure_root_available(root: &Path) -> Result<(), KbCaptureError> {
    let available = fs::read_dir(root)?
        .filter_map(Result::ok)
        .any(|entry| !should_ignore_relative(Path::new(&entry.file_name())));
    if available {
        return Ok(());
    }
    Err(KbCaptureError::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "the folder is empty; its disk may be disconnected",
    )))
}

/// Index `dir_entries` and the folders below them into `out`; returns whether every file was seen.
fn walk_directory_in_place(
    root: &Path,
    dir_entries: fs::ReadDir,
    previous: Option<&LocalIndexSnapshot>,
    config: &LocalIndexConfig,
    out: &mut BTreeMap<String, IndexedLocalFile>,
) -> bool {
    let mut complete = true;
    let mut entries = Vec::new();
    for entry in dir_entries {
        match entry {
            Ok(entry) => entries.push(entry),
            Err(_) => complete = false,
        }
    }
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        if out.len() >= config.max_files {
            return false;
        }
        let file_name = entry.file_name();
        let name_str = file_name.to_string_lossy();
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            complete = false;
            continue;
        };
        // Never follow symlinks when indexing external folders in place.
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if IGNORED_DIRECTORY_NAMES.contains(&name_str.as_ref()) || name_str.starts_with('.') {
                continue;
            }
            complete &= match fs::read_dir(&path) {
                Ok(children) => walk_directory_in_place(root, children, previous, config, out),
                Err(_) => false,
            };
        } else if meta.is_file() {
            if IGNORED_FILE_NAMES.contains(&name_str.as_ref()) || name_str.starts_with('.') {
                continue;
            }
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let rel_key = to_forward_slash_path(rel);
            if rel_key.is_empty() {
                continue;
            }

            let mtime_ms = metadata_mtime_ms(&meta);
            // Reuse cached hash/text only for large files (> 1 MiB) whose size and mtime match
            // and whose mtime predates the previous scan by > 2s (avoiding same-millisecond race misses).
            if meta.len() > 1024 * 1024
                && let Some(prev_snap) = previous
                && let Some(prev_file) = prev_snap.files.get(&rel_key)
                && prev_file.byte_size == meta.len()
                && prev_file.mtime_ms == mtime_ms
                && prev_snap.scanned_at_ms.saturating_sub(mtime_ms) > 2_000
            {
                out.insert(rel_key, prev_file.clone());
                continue;
            }

            match index_single_file(&path, &rel_key, &meta, config) {
                Ok(Some(indexed)) => {
                    out.insert(rel_key, indexed);
                }
                Ok(None) => {}
                Err(_) => complete = false,
            }
        }
    }
    complete
}

fn index_single_file(
    path: &Path,
    relative_path: &str,
    meta: &Metadata,
    config: &LocalIndexConfig,
) -> Result<Option<IndexedLocalFile>, KbCaptureError> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(relative_path)
        .to_string();
    let file_type = normalized_extension(path);
    let text_kind = classify_text_format(&file_type, &file_name);

    if text_kind.is_none() && !config.include_binary_metadata {
        return Ok(None);
    }

    let byte_size = meta.len();
    let mtime_ms = metadata_mtime_ms(meta);
    let should_extract_text = text_kind.is_some() && byte_size <= config.max_file_bytes;

    let (content_sha256, raw_bytes) = hash_and_optionally_read(path, should_extract_text)?;
    let extracted_text = match (text_kind, raw_bytes) {
        (Some(format), Some(bytes)) => extract_text_for_format(format, &bytes),
        _ => String::new(),
    };

    Ok(Some(IndexedLocalFile {
        relative_path: relative_path.to_string(),
        external_path: path.to_string_lossy().into_owned(),
        file_name,
        file_type,
        byte_size,
        mtime_ms,
        content_sha256,
        extracted_text,
    }))
}

#[derive(Clone, Copy)]
enum TextFormat {
    MarkdownOrPlain,
    Html,
    Json,
    Csv,
    Code,
}

fn classify_text_format(ext: &str, file_name: &str) -> Option<TextFormat> {
    match ext {
        "md" | "markdown" | "mdx" | "txt" | "rst" | "org" | "adoc" | "log" => {
            Some(TextFormat::MarkdownOrPlain)
        }
        "html" | "htm" | "xhtml" => Some(TextFormat::Html),
        "json" | "jsonl" | "ndjson" => Some(TextFormat::Json),
        "csv" | "tsv" => Some(TextFormat::Csv),
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "java" | "kt"
        | "swift" | "c" | "cc" | "cpp" | "h" | "hpp" | "sql" | "sh" | "bash" | "zsh" | "nix"
        | "toml" | "yaml" | "yml" | "css" | "scss" | "xml" | "graphql" | "proto" | "just" => {
            Some(TextFormat::Code)
        }
        "" if matches!(
            file_name.to_ascii_lowercase().as_str(),
            "justfile" | "makefile" | "dockerfile" | "readme" | "license"
        ) =>
        {
            Some(TextFormat::Code)
        }
        _ => None,
    }
}

fn extract_text_for_format(format: TextFormat, bytes: &[u8]) -> String {
    // Skip files carrying NUL bytes (mislabelled binary payloads).
    if bytes.contains(&0) {
        return String::new();
    }
    let Ok(utf8) = std::str::from_utf8(bytes) else {
        return String::new();
    };

    match format {
        TextFormat::MarkdownOrPlain | TextFormat::Code => normalize_markdown(utf8),
        TextFormat::Html => strip_html_to_text(utf8),
        TextFormat::Json => {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(utf8)
                && let Ok(pretty) = serde_json::to_string_pretty(&parsed)
            {
                return pretty;
            }
            normalize_markdown(utf8)
        }
        TextFormat::Csv => utf8
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn hash_and_optionally_read(
    path: &Path,
    retain_bytes: bool,
) -> Result<(String, Option<Vec<u8>>), KbCaptureError> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut retained = retain_bytes.then(Vec::new);
    let mut chunk = [0u8; 64 * 1024];

    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
        if let Some(buf) = &mut retained {
            buf.extend_from_slice(&chunk[..read]);
        }
    }

    let digest = hasher.finalize();
    let mut hex_out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex_out, "{byte:02x}");
    }
    Ok((hex_out, retained))
}

fn diff_snapshots(
    previous: Option<&LocalIndexSnapshot>,
    canonical_root: &Path,
    current_files: &BTreeMap<String, IndexedLocalFile>,
) -> Vec<LocalIndexDelta> {
    let mut deltas = Vec::new();
    let Some(prev) = previous else {
        for (rel, file) in current_files {
            deltas.push(LocalIndexDelta {
                kind: LocalIndexDeltaKind::Added,
                relative_path: rel.clone(),
                external_path: file.external_path.clone(),
                previous_sha256: None,
                file: Some(file.clone()),
            });
        }
        return deltas;
    };

    for (rel, curr) in current_files {
        match prev.files.get(rel) {
            None => deltas.push(LocalIndexDelta {
                kind: LocalIndexDeltaKind::Added,
                relative_path: rel.clone(),
                external_path: curr.external_path.clone(),
                previous_sha256: None,
                file: Some(curr.clone()),
            }),
            Some(old) if old.content_sha256 != curr.content_sha256 => {
                deltas.push(LocalIndexDelta {
                    kind: LocalIndexDeltaKind::Modified,
                    relative_path: rel.clone(),
                    external_path: curr.external_path.clone(),
                    previous_sha256: Some(old.content_sha256.clone()),
                    file: Some(curr.clone()),
                });
            }
            Some(_) => {}
        }
    }

    for (rel, old) in &prev.files {
        if !current_files.contains_key(rel) {
            let ext = if old.external_path.is_empty() {
                canonical_root.join(rel).to_string_lossy().into_owned()
            } else {
                old.external_path.clone()
            };
            deltas.push(LocalIndexDelta {
                kind: LocalIndexDeltaKind::Removed,
                relative_path: rel.clone(),
                external_path: ext,
                previous_sha256: Some(old.content_sha256.clone()),
                file: None,
            });
        }
    }

    deltas
}

fn normalized_extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn to_forward_slash_path(rel: &Path) -> String {
    rel.components()
        .filter_map(|comp| match comp {
            std::path::Component::Normal(seg) => seg.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn should_ignore_relative(rel: &Path) -> bool {
    rel.components().any(|comp| {
        if let std::path::Component::Normal(seg) = comp {
            let s = seg.to_string_lossy();
            s.starts_with('.')
                || IGNORED_DIRECTORY_NAMES.contains(&s.as_ref())
                || IGNORED_FILE_NAMES.contains(&s.as_ref())
        } else {
            false
        }
    })
}

fn canonicalize_allowing_missing(path: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(path) {
        return canon;
    }
    let normalized = normalize_lexical(path);
    let mut cursor = normalized.as_path();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while let Some(parent) = cursor.parent() {
        if let Some(name) = cursor.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(canon_parent) = fs::canonicalize(parent) {
            let mut rebuilt = canon_parent;
            for seg in tail.into_iter().rev() {
                rebuilt.push(seg);
            }
            return normalize_lexical(&rebuilt);
        }
        cursor = parent;
    }
    normalized
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn metadata_mtime_ms(meta: &Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
