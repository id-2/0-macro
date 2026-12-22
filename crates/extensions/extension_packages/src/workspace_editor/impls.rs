use crate::executor_adapters::files::FilesConfinement;
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &["toolWorkspaceFiles", "workspaceFilesAdapter"];

pub const MAX_EDIT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TREE_ENTRIES: usize = 40_000;
pub const MAX_SEARCH_HITS: usize = 2_000;
pub const MAX_SEARCH_FILES: usize = 500;
pub const REGEX_DEADLINE_MS: u64 = 3_000;
pub const MAX_LIST_DEPTH: u8 = 3;
pub const MAX_EXECUTOR_CHUNK_BYTES: usize = 262_144;
pub const MAX_LEASE_SEARCH_RESULTS: u32 = 500;

/// Kind of filesystem entry matching `roxd` Contract 17.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileEntryKind {
    File,
    Directory,
    Symlink,
}

/// Metadata entry matching `roxd` Contract 17.2 `FileEntryInfo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntryInfo {
    pub name: String,
    pub kind: FileEntryKind,
    pub size: u64,
    pub modified_at_ms: u64,
    pub revision: String,
}

/// Search match matching `roxd` Contract 17.2 `FileSearchMatch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSearchMatch {
    pub path: String,
    pub line: u32,
    pub text: String,
}

/// Files lease request matching `roxd` Contract 17.2 `FilesRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum FilesLeaseRequest {
    #[serde(rename_all = "camelCase")]
    List { path: String, depth: u8 },
    #[serde(rename_all = "camelCase")]
    Stat { path: String },
    #[serde(rename_all = "camelCase")]
    Read {
        path: String,
        offset: u64,
        length: u32,
    },
    #[serde(rename_all = "camelCase")]
    Write {
        path: String,
        chunk_base64: String,
        seq: u64,
        last: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        if_revision: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Rename { from: String, to: String },
    #[serde(rename_all = "camelCase")]
    MakeDir { path: String },
    #[serde(rename_all = "camelCase")]
    Search {
        path: String,
        query: String,
        max_results: u32,
    },
}

/// Files lease response matching `roxd` Contract 17.2 `FilesResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum FilesLeaseResponse {
    #[serde(rename_all = "camelCase")]
    Entries {
        entries: Vec<FileEntryInfo>,
    },
    #[serde(rename_all = "camelCase")]
    Stat {
        entry: FileEntryInfo,
    },
    #[serde(rename_all = "camelCase")]
    Chunk {
        data_base64: String,
        seq: u64,
        last: bool,
        revision: String,
    },
    #[serde(rename_all = "camelCase")]
    Written {
        revision: String,
    },
    Done,
    #[serde(rename_all = "camelCase")]
    Matches {
        matches: Vec<FileSearchMatch>,
    },
}

/// Computes the `roxd` Contract 17.2 optimistic revision token `<mtime_ns>-<size>`.
pub fn compute_file_revision(meta: &Metadata) -> String {
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("{mtime_ns}-{}", meta.len())
}

fn metadata_to_entry_info(root_real: &Path, path: &Path, meta: &Metadata) -> FileEntryInfo {
    let rel = path
        .strip_prefix(root_real)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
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
        revision: compute_file_revision(meta),
    }
}

fn split_parent_and_name(rel_path: &str) -> Result<(String, String), ExecutorError> {
    let normalized = rel_path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return Err(ExecutorError::new(
            ExecutorErrorCode::InvalidName,
            "path must be a non-empty relative path inside the workspace",
        ));
    }
    let Some((parent, name)) = trimmed.rsplit_once('/') else {
        FilesConfinement::validate_name(trimmed)?;
        return Ok((String::new(), trimmed.to_owned()));
    };
    FilesConfinement::validate_name(name)?;
    Ok((parent.to_owned(), name.to_owned()))
}

/// One node in the workspace file tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeEntry {
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Opened file payload with SHA-256 revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedFile {
    pub path: String,
    pub content: String,
    pub sha256: String,
    pub read_only: bool,
    pub size: usize,
}

/// Result of a revision-checked write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum WriteOutcome {
    Written {
        sha256: String,
    },
    Conflict {
        current_sha256: String,
        current_content: String,
    },
}

/// One text search match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub snippet: String,
}

/// Search outcome with truncation flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
}

/// Read-only `workspace-files` agent tool request.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum WorkspaceFilesToolInput {
    Root,
    Tree {
        #[serde(default)]
        prefix: String,
    },
    Find {
        query: String,
        #[serde(default)]
        is_regex: bool,
    },
    Read {
        path: String,
    },
}

#[derive(Debug, Clone)]
struct CachedFile {
    size: u64,
    text: String,
}

/// Workspace editor configuration.
#[derive(Debug, Clone)]
pub struct EditorConfig {
    pub excluded_directories: BTreeSet<String>,
    pub show_hidden: bool,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            excluded_directories: [".git", "node_modules", "vendor"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            show_hidden: true,
        }
    }
}

/// Per-session workspace editor adapter.
#[derive(Debug)]
pub struct WorkspaceEditorService {
    confinement: FilesConfinement,
    config: EditorConfig,
    search_cache: BTreeMap<String, CachedFile>,
    saved_tabs_kv: BTreeMap<String, Vec<String>>,
    pending_writes: BTreeMap<String, (u64, Vec<u8>)>,
    enabled: bool,
}

impl WorkspaceEditorService {
    pub fn new(
        workspace_root: impl AsRef<Path>,
        config: EditorConfig,
    ) -> Result<Self, ExecutorError> {
        let confinement = FilesConfinement::new(workspace_root)?;
        Ok(Self {
            confinement,
            config,
            search_cache: BTreeMap::new(),
            saved_tabs_kv: BTreeMap::new(),
            pending_writes: BTreeMap::new(),
            enabled: true,
        })
    }

    pub fn search_cache_len(&self) -> usize {
        self.search_cache.len()
    }

    pub fn saved_tabs(&self, session_id: &str) -> Option<&[String]> {
        self.saved_tabs_kv.get(session_id).map(Vec::as_slice)
    }

    pub fn save_tabs(&mut self, session_id: &str, tabs: Vec<String>) {
        // Persist at most 12 tab paths; never persist unsaved draft contents.
        self.saved_tabs_kv
            .insert(session_id.to_owned(), tabs.into_iter().take(12).collect());
    }

    /// Walks the workspace tree up to `MAX_TREE_ENTRIES`, skipping excluded dirs and external symlinks.
    pub fn tree(
        &mut self,
        prefix: &str,
        has_files_read: bool,
    ) -> Result<Vec<TreeEntry>, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        if !has_files_read {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "files.read permission is required",
            ));
        }
        let start_dir = self.confinement.resolve_existing_dir("tree", prefix)?;
        let root_real = self.confinement.root().to_path_buf();
        let mut out = Vec::new();
        self.walk_dir(&root_real, &start_dir, &mut out)?;
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn walk_dir(
        &self,
        root_real: &Path,
        dir: &Path,
        out: &mut Vec<TreeEntry>,
    ) -> Result<(), ExecutorError> {
        if out.len() >= MAX_TREE_ENTRIES {
            return Ok(());
        }
        let entries = fs::read_dir(dir).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read_dir failed: {err}"),
            )
        })?;
        for item in entries {
            if out.len() >= MAX_TREE_ENTRIES {
                break;
            }
            let item = item.map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("dir entry error: {err}"),
                )
            })?;
            let name = item.file_name().to_string_lossy().into_owned();
            if !self.config.show_hidden && name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let sym_meta = fs::symlink_metadata(&path).map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("stat failed: {err}"),
                )
            })?;
            // Skip any symlink escaping the workspace root.
            if sym_meta.file_type().is_symlink() {
                match fs::canonicalize(&path) {
                    Ok(target) if self.confinement.assert_inside(&target).is_ok() => {}
                    _ => continue,
                }
            }
            let is_dir = sym_meta.is_dir();
            if is_dir && self.config.excluded_directories.contains(&name) {
                continue;
            }
            let rel = path
                .strip_prefix(root_real)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(TreeEntry {
                path: rel,
                is_dir,
                size: sym_meta.len(),
            });
            if is_dir {
                self.walk_dir(root_real, &path, out)?;
            }
        }
        Ok(())
    }

    /// Reads a workspace file and returns its UTF-8 content + SHA-256 revision.
    pub fn read_file(
        &mut self,
        rel_path: &str,
        has_files_read: bool,
    ) -> Result<OpenedFile, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        if !has_files_read {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "files.read permission is required",
            ));
        }
        let real = self.confinement.resolve_existing("read", rel_path)?;
        let bytes = fs::read(&real).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read failed: {err}"),
            )
        })?;
        let sha256 = FilesConfinement::sha256_hex(&bytes);
        let read_only = bytes.len() > MAX_EDIT_BYTES;
        let content = String::from_utf8_lossy(&bytes).into_owned();
        Ok(OpenedFile {
            path: rel_path.to_owned(),
            content,
            sha256,
            read_only,
            size: bytes.len(),
        })
    }

    /// Writes `content` to `rel_path` ONLY when the file's current SHA-256 matches
    /// `expected_sha256` (when provided). On mismatch, returns `WriteOutcome::Conflict`
    /// without modifying the file on disk. Passing `expected_sha256: None` performs an
    /// explicit user-confirmed Overwrite.
    pub fn write_if_revision(
        &mut self,
        rel_path: &str,
        content: &str,
        expected_sha256: Option<&str>,
        has_files_write: bool,
    ) -> Result<WriteOutcome, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        if !has_files_write {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "files.write permission is required",
            ));
        }
        if content.len() > MAX_EDIT_BYTES {
            return Err(ExecutorError::new(
                ExecutorErrorCode::TooLarge,
                "file exceeds 4 MiB edit limit",
            ));
        }
        let real = self
            .confinement
            .resolve_existing("write_if_revision", rel_path)?;
        let current_bytes = fs::read(&real).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read failed: {err}"),
            )
        })?;
        let current_sha256 = FilesConfinement::sha256_hex(&current_bytes);
        if let Some(expected) = expected_sha256
            && expected != current_sha256
        {
            return Ok(WriteOutcome::Conflict {
                current_sha256,
                current_content: String::from_utf8_lossy(&current_bytes).into_owned(),
            });
        }

        // Write via sibling temp file + atomic rename in the same directory.
        let parent = real.parent().unwrap_or_else(|| self.confinement.root());
        let file_name = real
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_owned());
        let tmp_path = parent.join(format!(".{file_name}.rox-tmp"));
        fs::write(&tmp_path, content.as_bytes()).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("write failed: {err}"),
            )
        })?;
        fs::rename(&tmp_path, &real).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("commit failed: {err}"),
            )
        })?;

        let new_sha = FilesConfinement::sha256_hex(content.as_bytes());
        self.search_cache.insert(
            rel_path.to_owned(),
            CachedFile {
                size: content.len() as u64,
                text: content.to_owned(),
            },
        );
        Ok(WriteOutcome::Written { sha256: new_sha })
    }

    /// Searches workspace files for literal text or linear-time regex, bounded by hit/file/time limits.
    pub fn search_text(
        &mut self,
        query: &str,
        is_regex: bool,
        has_files_read: bool,
    ) -> Result<SearchResult, ExecutorError> {
        if query.is_empty() {
            return Ok(SearchResult {
                hits: Vec::new(),
                truncated: false,
            });
        }
        let pattern = if is_regex {
            RegexBuilder::new(query)
                .size_limit(2 * 1024 * 1024)
                .build()
                .map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("invalid regex: {err}"),
                    )
                })?
        } else {
            RegexBuilder::new(&regex::escape(query))
                .build()
                .map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("pattern error: {err}"),
                    )
                })?
        };

        let started = Instant::now();
        let deadline = Duration::from_millis(REGEX_DEADLINE_MS);
        let entries = self.tree("", has_files_read)?;
        let mut hits = Vec::new();
        let mut truncated = false;
        let mut files_scanned = 0usize;

        for entry in entries {
            if entry.is_dir || entry.size as usize > MAX_EDIT_BYTES {
                continue;
            }
            if files_scanned >= MAX_SEARCH_FILES {
                truncated = true;
                break;
            }
            if started.elapsed() > deadline {
                return Err(ExecutorError::new(
                    ExecutorErrorCode::RegexTimeout,
                    "search exceeded deadline",
                ));
            }
            files_scanned += 1;

            let text = if let Some(cached) = self.search_cache.get(&entry.path)
                && cached.size == entry.size
            {
                cached.text.clone()
            } else {
                let opened = self.read_file(&entry.path, has_files_read)?;
                self.search_cache.insert(
                    entry.path.clone(),
                    CachedFile {
                        size: entry.size,
                        text: opened.content.clone(),
                    },
                );
                opened.content
            };

            for (line_idx, line) in text.lines().enumerate() {
                if let Some(m) = pattern.find(line) {
                    hits.push(SearchHit {
                        path: entry.path.clone(),
                        line: line_idx + 1,
                        column: m.start() + 1,
                        snippet: line.chars().take(200).collect(),
                    });
                    if hits.len() >= MAX_SEARCH_HITS {
                        truncated = true;
                        break;
                    }
                }
            }
            if truncated {
                break;
            }
        }

        Ok(SearchResult { hits, truncated })
    }

    /// Executes the read-only `workspace-files` agent tool.
    pub fn call_workspace_files_tool(
        &mut self,
        input: WorkspaceFilesToolInput,
        has_files_read: bool,
    ) -> Result<serde_json::Value, ExecutorError> {
        match input {
            WorkspaceFilesToolInput::Root => Ok(serde_json::json!({
                "root": self.confinement.root().to_string_lossy(),
            })),
            WorkspaceFilesToolInput::Tree { prefix } => {
                let entries = self.tree(&prefix, has_files_read)?;
                Ok(serde_json::to_value(entries).unwrap_or_default())
            }
            WorkspaceFilesToolInput::Find { query, is_regex } => {
                let result = self.search_text(&query, is_regex, has_files_read)?;
                Ok(serde_json::to_value(result).unwrap_or_default())
            }
            WorkspaceFilesToolInput::Read { path } => {
                let opened = self.read_file(&path, has_files_read)?;
                Ok(serde_json::to_value(opened).unwrap_or_default())
            }
        }
    }

    /// Executes a `roxd` Contract 17.2 file lease request strictly inside workspace confinement.
    pub fn execute_files_lease(
        &mut self,
        request: FilesLeaseRequest,
        has_files_read: bool,
        has_files_write: bool,
    ) -> Result<FilesLeaseResponse, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        match request {
            FilesLeaseRequest::List { path, depth } => {
                if !has_files_read {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.read permission is required",
                    ));
                }
                if depth == 0 || depth > MAX_LIST_DEPTH {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("list depth must be between 1 and {MAX_LIST_DEPTH}"),
                    ));
                }
                let start_dir = self.confinement.resolve_existing_dir("list", &path)?;
                let root_real = self.confinement.root().to_path_buf();
                let mut entries = Vec::new();
                self.collect_lease_entries(&root_real, &start_dir, depth, &mut entries)?;
                entries.sort_by(|a, b| a.name.cmp(&b.name));
                Ok(FilesLeaseResponse::Entries { entries })
            }
            FilesLeaseRequest::Stat { path } => {
                if !has_files_read {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.read permission is required",
                    ));
                }
                let target = self.confinement.resolve_existing("stat", &path)?;
                let meta = fs::symlink_metadata(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("stat failed: {err}"),
                    )
                })?;
                let entry = metadata_to_entry_info(self.confinement.root(), &target, &meta);
                Ok(FilesLeaseResponse::Stat { entry })
            }
            FilesLeaseRequest::Read {
                path,
                offset,
                length,
            } => {
                if !has_files_read {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.read permission is required",
                    ));
                }
                let bounded_len = (length as usize).min(MAX_EXECUTOR_CHUNK_BYTES);
                let target = self.confinement.resolve_existing("read", &path)?;
                let meta = fs::metadata(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("stat failed: {err}"),
                    )
                })?;
                if !meta.is_file() {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "read target is not a regular file",
                    ));
                }
                let revision = compute_file_revision(&meta);
                let mut file = fs::File::open(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("open failed: {err}"),
                    )
                })?;
                file.seek(SeekFrom::Start(offset)).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("seek failed: {err}"),
                    )
                })?;
                let mut buf = vec![0u8; bounded_len];
                let n = file.read(&mut buf).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("read failed: {err}"),
                    )
                })?;
                buf.truncate(n);
                let last = offset.saturating_add(n as u64) >= meta.len();
                Ok(FilesLeaseResponse::Chunk {
                    data_base64: BASE64.encode(&buf),
                    seq: 0,
                    last,
                    revision,
                })
            }
            FilesLeaseRequest::Write {
                path,
                chunk_base64,
                seq,
                last,
                if_revision,
            } => {
                if !has_files_write {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.write permission is required",
                    ));
                }
                let (parent_rel, child_name) = split_parent_and_name(&path)?;
                let target = self
                    .confinement
                    .resolve_new("write", &parent_rel, &child_name)?;
                let raw = BASE64.decode(chunk_base64.as_bytes()).map_err(|_| {
                    ExecutorError::new(ExecutorErrorCode::InvalidInput, "invalid base64 chunk")
                })?;
                if raw.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::TooLarge,
                        format!("chunk exceeds {MAX_EXECUTOR_CHUNK_BYTES} bytes"),
                    ));
                }
                let next_seq = if seq == 0 {
                    self.pending_writes.insert(path.clone(), (1, raw));
                    1
                } else {
                    let Some(entry) = self.pending_writes.get_mut(&path) else {
                        return Err(ExecutorError::new(
                            ExecutorErrorCode::InvalidInput,
                            "unexpected non-zero chunk seq without initial chunk",
                        ));
                    };
                    if entry.0 != seq {
                        return Err(ExecutorError::new(
                            ExecutorErrorCode::InvalidInput,
                            format!("expected chunk seq {}, got {seq}", entry.0),
                        ));
                    }
                    entry.1.extend_from_slice(&raw);
                    entry.0 += 1;
                    entry.0
                };
                if !last {
                    return Ok(FilesLeaseResponse::Written {
                        revision: format!("pending-{next_seq}"),
                    });
                }
                let (_, completed) = self.pending_writes.remove(&path).unwrap_or((0, Vec::new()));
                if completed.len() > MAX_EDIT_BYTES {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::TooLarge,
                        "file exceeds 4 MiB edit limit",
                    ));
                }
                if let Some(expected_rev) = if_revision {
                    match fs::metadata(&target) {
                        Ok(current_meta) => {
                            let actual_rev = compute_file_revision(&current_meta);
                            if actual_rev != expected_rev {
                                return Err(ExecutorError::new(
                                    ExecutorErrorCode::RevisionConflict,
                                    format!(
                                        "revision mismatch: expected {expected_rev}, found {actual_rev}"
                                    ),
                                ));
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                            if !expected_rev.is_empty() && expected_rev != "none" {
                                return Err(ExecutorError::new(
                                    ExecutorErrorCode::RevisionConflict,
                                    format!(
                                        "revision mismatch: expected {expected_rev}, file missing"
                                    ),
                                ));
                            }
                        }
                        Err(err) => {
                            return Err(ExecutorError::new(
                                ExecutorErrorCode::InvalidInput,
                                format!("stat failed: {err}"),
                            ));
                        }
                    }
                }
                let parent = target.parent().unwrap_or_else(|| self.confinement.root());
                let tmp_path = parent.join(format!(".{child_name}.rox-lease-tmp"));
                {
                    let mut tmp_file = OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(true)
                        .open(&tmp_path)
                        .map_err(|err| {
                            ExecutorError::new(
                                ExecutorErrorCode::InvalidInput,
                                format!("write failed: {err}"),
                            )
                        })?;
                    tmp_file.write_all(&completed).map_err(|err| {
                        ExecutorError::new(
                            ExecutorErrorCode::InvalidInput,
                            format!("write failed: {err}"),
                        )
                    })?;
                    tmp_file.sync_all().map_err(|err| {
                        ExecutorError::new(
                            ExecutorErrorCode::InvalidInput,
                            format!("sync failed: {err}"),
                        )
                    })?;
                }
                fs::rename(&tmp_path, &target).map_err(|err| {
                    let _ = fs::remove_file(&tmp_path);
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("commit failed: {err}"),
                    )
                })?;
                let new_meta = fs::metadata(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("stat failed: {err}"),
                    )
                })?;
                if let Ok(text) = std::str::from_utf8(&completed) {
                    self.search_cache.insert(
                        path,
                        CachedFile {
                            size: completed.len() as u64,
                            text: text.to_owned(),
                        },
                    );
                }
                Ok(FilesLeaseResponse::Written {
                    revision: compute_file_revision(&new_meta),
                })
            }
            FilesLeaseRequest::Rename { from, to } => {
                if !has_files_write {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.write permission is required",
                    ));
                }
                let src = self.confinement.resolve_existing("rename", &from)?;
                let (dst_parent, dst_name) = split_parent_and_name(&to)?;
                let dst = self
                    .confinement
                    .resolve_new("rename", &dst_parent, &dst_name)?;
                if src == self.confinement.root() || dst == self.confinement.root() {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PathEscape,
                        "cannot rename the workspace root itself",
                    ));
                }
                fs::rename(&src, &dst).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("rename failed: {err}"),
                    )
                })?;
                Ok(FilesLeaseResponse::Done)
            }
            FilesLeaseRequest::MakeDir { path } => {
                if !has_files_write {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "files.write permission is required",
                    ));
                }
                let (parent_rel, dir_name) = split_parent_and_name(&path)?;
                let target = self
                    .confinement
                    .resolve_new("make_dir", &parent_rel, &dir_name)?;
                fs::create_dir(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        format!("mkdir failed: {err}"),
                    )
                })?;
                let created = fs::canonicalize(&target).map_err(|err| {
                    ExecutorError::new(
                        ExecutorErrorCode::PathEscape,
                        format!("created dir check failed: {err}"),
                    )
                })?;
                self.confinement.assert_inside(&created)?;
                Ok(FilesLeaseResponse::Done)
            }
            FilesLeaseRequest::Search {
                path,
                query,
                max_results,
            } => {
                if query.is_empty() {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "search query must not be empty",
                    ));
                }
                let limit = max_results.clamp(1, MAX_LEASE_SEARCH_RESULTS) as usize;
                let prefix = path.trim_start_matches("./").trim_end_matches('/');
                let result = self.search_text(&query, false, has_files_read)?;
                let matches = result
                    .hits
                    .into_iter()
                    .filter(|hit| {
                        prefix.is_empty()
                            || prefix == "."
                            || hit.path == prefix
                            || hit.path.starts_with(&format!("{prefix}/"))
                    })
                    .take(limit)
                    .map(|hit| FileSearchMatch {
                        path: hit.path,
                        line: hit.line as u32,
                        text: hit.snippet,
                    })
                    .collect();
                Ok(FilesLeaseResponse::Matches { matches })
            }
        }
    }

    fn collect_lease_entries(
        &self,
        root_real: &Path,
        dir: &Path,
        remaining_depth: u8,
        out: &mut Vec<FileEntryInfo>,
    ) -> Result<(), ExecutorError> {
        if remaining_depth == 0 || out.len() >= MAX_TREE_ENTRIES {
            return Ok(());
        }
        let entries = fs::read_dir(dir).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read_dir failed: {err}"),
            )
        })?;
        for item in entries {
            if out.len() >= MAX_TREE_ENTRIES {
                break;
            }
            let item = item.map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("dir entry error: {err}"),
                )
            })?;
            let name = item.file_name().to_string_lossy().into_owned();
            if !self.config.show_hidden && name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let meta = fs::symlink_metadata(&path).map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("stat failed: {err}"),
                )
            })?;
            let is_symlink = meta.file_type().is_symlink();
            if is_symlink {
                match fs::canonicalize(&path) {
                    Ok(target) if self.confinement.assert_inside(&target).is_ok() => {}
                    _ => continue,
                }
            }
            let is_dir = meta.is_dir();
            if is_dir && self.config.excluded_directories.contains(&name) {
                continue;
            }
            out.push(metadata_to_entry_info(root_real, &path, &meta));
            if is_dir && !is_symlink && remaining_depth > 1 {
                self.collect_lease_entries(root_real, &path, remaining_depth - 1, out)?;
            }
        }
        Ok(())
    }

    /// Disables the editor: drops in-memory search cache; keeps saved tab list for re-enable.
    pub fn disable(&mut self) {
        self.enabled = false;
        self.search_cache.clear();
        self.pending_writes.clear();
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Deletes all package-owned state (saved tabs + search cache) without touching workspace files.
    pub fn delete_data(&mut self) {
        self.disable();
        self.saved_tabs_kv.clear();
    }
}
