//! B12 `rox.workspace-editor` («Редактор рабочей копии») — server & `roxd` `files` adapter module.
//!
//! Adapted from `abdoutelb/bb-plugin-files-editor` (commit
//! `aa5b5f8fe26ac6ed373ca1e8e3651d7ace210e39`, MIT, Copyright (c) 2026 AbdElrahman Telb).
//! Provides workspace file tree, text/regex search, SHA-256 revision-checked saves
//! (producing explicit `Conflict` on concurrent external edits instead of silent overwrite),
//! and the read-only `workspace-files` agent tool.

use crate::executor_adapters::files::FilesConfinement;
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &["toolWorkspaceFiles", "workspaceFilesAdapter"];

pub const MAX_EDIT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TREE_ENTRIES: usize = 40_000;
pub const MAX_SEARCH_HITS: usize = 2_000;
pub const MAX_SEARCH_FILES: usize = 500;
pub const REGEX_DEADLINE_MS: u64 = 3_000;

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

    /// Disables the editor: drops in-memory search cache; keeps saved tab list for re-enable.
    pub fn disable(&mut self) {
        self.enabled = false;
        self.search_cache.clear();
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

#[cfg(test)]
mod test;
