//! B11 `rox.machine-files` («Файлы машины») — server & `roxd` `files` adapter module.
//!
//! Adapted from `xMinor-1/bb-plugins` (`plugins/file-manager`, commit
//! `4944f5f9737f20aeccd8e2bb1e6742ca046a3775`, MIT, Copyright (c) 2026 Foma).
//! Operates strictly inside an explicitly granted machine directory via
//! [`FilesConfinement`]; symlinks escaping the granted directory are refused
//! with `path_escape` and audited without recording file contents.

use crate::executor_adapters::files::{DeniedAuditRecord, FilesConfinement};
use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Handler names exported by this server module (checked against `rox-extension.json`).
pub const HANDLERS: &[&str] = &["filesAdapter", "runUploadGc"];

const STAGING_DIR: &str = ".rox-uploads";

/// Access mode for a host-granted directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantMode {
    Read,
    ReadWrite,
}

/// Explicit directory grant issued by the user for one machine.
#[derive(Debug, Clone)]
pub struct DirectoryGrant {
    pub grant_id: String,
    pub profile_id: String,
    pub install_id: String,
    pub machine_id: String,
    pub mode: GrantMode,
    pub active: bool,
    pub confinement: FilesConfinement,
}

/// One directory entry returned by `list` / `stat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub relative_path: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Prompt attachment descriptor produced when passing a file to an agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentFileAttachment {
    pub session_id: String,
    pub uri: String,
    pub name: String,
    pub mime_type: String,
    pub size: u64,
}

/// Resumable chunked upload session held on the executor.
#[derive(Debug, Clone)]
pub struct UploadSession {
    pub upload_id: String,
    pub grant_id: String,
    pub parent_rel: String,
    pub target_name: String,
    pub expected_size: u64,
    pub received_bytes: u64,
    pub part_path: PathBuf,
    pub created_at_ms: u64,
}

/// Server/executor service for `rox.machine-files`.
#[derive(Debug, Default)]
pub struct MachineFilesService {
    grants: BTreeMap<String, DirectoryGrant>,
    uploads: BTreeMap<String, UploadSession>,
    last_folder_kv: BTreeMap<String, String>,
    next_upload_seq: u64,
    enabled: bool,
}

impl MachineFilesService {
    pub fn new() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Registers an explicitly user-granted directory for `(profile_id, install_id, machine_id)`.
    pub fn register_grant(
        &mut self,
        grant_id: impl Into<String>,
        profile_id: impl Into<String>,
        install_id: impl Into<String>,
        machine_id: impl Into<String>,
        directory: impl AsRef<Path>,
        mode: GrantMode,
    ) -> Result<(), ExecutorError> {
        let confinement = FilesConfinement::new(directory)?;
        let grant_id = grant_id.into();
        self.grants.insert(
            grant_id.clone(),
            DirectoryGrant {
                grant_id,
                profile_id: profile_id.into(),
                install_id: install_id.into(),
                machine_id: machine_id.into(),
                mode,
                active: true,
                confinement,
            },
        );
        Ok(())
    }

    fn grant_mut(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        need_write: bool,
    ) -> Result<&mut DirectoryGrant, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled and directory grant was revoked",
            ));
        }
        let Some(grant) = self.grants.get_mut(grant_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "directory grant does not exist or was revoked",
            ));
        };
        if grant.profile_id != profile_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "grant not found in this profile",
            ));
        }
        if !grant.active {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "directory grant was revoked",
            ));
        }
        if need_write && grant.mode != GrantMode::ReadWrite {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "files.write grant is required for this operation",
            ));
        }
        Ok(grant)
    }

    /// Lists entries inside a directory within the granted root. Filters internal staging dir.
    pub fn list(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        rel_dir: &str,
        show_hidden: bool,
    ) -> Result<Vec<FileEntry>, ExecutorError> {
        let grant = self.grant_mut(profile_id, grant_id, false)?;
        let dir_real = grant.confinement.resolve_existing_dir("list", rel_dir)?;
        let root_real = grant.confinement.root().to_path_buf();
        let mut entries = Vec::new();
        for item in fs::read_dir(&dir_real).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read_dir failed: {err}"),
            )
        })? {
            let item = item.map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("entry error: {err}"),
                )
            })?;
            let name = item.file_name().to_string_lossy().into_owned();
            if name == STAGING_DIR {
                continue;
            }
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let meta = fs::symlink_metadata(&path).map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("stat error: {err}"),
                )
            })?;
            let rel = path
                .strip_prefix(&root_real)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            entries.push(FileEntry {
                name,
                relative_path: rel,
                is_dir: meta.is_dir(),
                size: meta.len(),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        self.last_folder_kv
            .insert(format!("{profile_id}:{grant_id}"), rel_dir.to_owned());
        Ok(entries)
    }

    /// Stats a file or directory inside the grant.
    pub fn stat(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        rel_path: &str,
    ) -> Result<FileEntry, ExecutorError> {
        let grant = self.grant_mut(profile_id, grant_id, false)?;
        let real = grant.confinement.resolve_existing("stat", rel_path)?;
        let meta = fs::metadata(&real).map_err(|err| {
            ExecutorError::new(ExecutorErrorCode::NotFound, format!("stat failed: {err}"))
        })?;
        let name = real
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rel = real
            .strip_prefix(grant.confinement.root())
            .unwrap_or(&real)
            .to_string_lossy()
            .replace('\\', "/");
        Ok(FileEntry {
            name,
            relative_path: rel,
            is_dir: meta.is_dir(),
            size: meta.len(),
        })
    }

    /// Reads file bytes from inside the grant. Refuses symlinks escaping the grant.
    pub fn read(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        rel_path: &str,
    ) -> Result<Vec<u8>, ExecutorError> {
        let grant = self.grant_mut(profile_id, grant_id, false)?;
        let real = grant.confinement.resolve_existing("read", rel_path)?;
        fs::read(&real).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("read failed: {err}"),
            )
        })
    }

    /// Creates a new folder inside the grant.
    pub fn create_folder(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        parent_rel: &str,
        name: &str,
    ) -> Result<FileEntry, ExecutorError> {
        let grant = self.grant_mut(profile_id, grant_id, true)?;
        let target = grant
            .confinement
            .resolve_new("create_folder", parent_rel, name)?;
        if target.exists() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NameExists,
                "folder already exists",
            ));
        }
        fs::create_dir(&target).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("create_dir failed: {err}"),
            )
        })?;
        let rel = target
            .strip_prefix(grant.confinement.root())
            .unwrap_or(&target)
            .to_string_lossy()
            .replace('\\', "/");
        Ok(FileEntry {
            name: name.to_owned(),
            relative_path: rel,
            is_dir: true,
            size: 0,
        })
    }

    /// Starts a resumable chunked upload into `parent_rel/target_name`.
    pub fn upload_start(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        parent_rel: &str,
        target_name: &str,
        expected_size: u64,
        now_ms: u64,
    ) -> Result<String, ExecutorError> {
        let (staging_root, upload_id) = {
            let grant = self.grant_mut(profile_id, grant_id, true)?;
            let _dest = grant
                .confinement
                .resolve_new("upload_start", parent_rel, target_name)?;
            let staging_root = grant.confinement.root().join(STAGING_DIR);
            self.next_upload_seq += 1;
            let upload_id = format!("upl-{}", self.next_upload_seq);
            (staging_root, upload_id)
        };
        fs::create_dir_all(&staging_root).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("failed creating upload staging dir: {err}"),
            )
        })?;
        let part_path = staging_root.join(format!("{upload_id}.part"));
        fs::write(&part_path, []).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("failed creating part file: {err}"),
            )
        })?;
        self.uploads.insert(
            upload_id.clone(),
            UploadSession {
                upload_id: upload_id.clone(),
                grant_id: grant_id.to_owned(),
                parent_rel: parent_rel.to_owned(),
                target_name: target_name.to_owned(),
                expected_size,
                received_bytes: 0,
                part_path,
                created_at_ms: now_ms,
            },
        );
        Ok(upload_id)
    }

    /// Appends one chunk at the expected offset.
    pub fn upload_chunk(
        &mut self,
        profile_id: &str,
        upload_id: &str,
        offset: u64,
        chunk: &[u8],
    ) -> Result<u64, ExecutorError> {
        let Some(session) = self.uploads.get(upload_id).cloned() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "upload session not found",
            ));
        };
        let _ = self.grant_mut(profile_id, &session.grant_id, true)?;
        if offset != session.received_bytes {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "chunk offset does not match received bytes",
            ));
        }
        let mut file = OpenOptions::new()
            .append(true)
            .open(&session.part_path)
            .map_err(|err| {
                ExecutorError::new(
                    ExecutorErrorCode::InvalidInput,
                    format!("cannot open upload part: {err}"),
                )
            })?;
        file.write_all(chunk).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("cannot write upload chunk: {err}"),
            )
        })?;
        let next_bytes = session.received_bytes + chunk.len() as u64;
        if let Some(s) = self.uploads.get_mut(upload_id) {
            s.received_bytes = next_bytes;
        }
        Ok(next_bytes)
    }

    /// Commits a finished chunked upload into the destination path, removing the part file.
    pub fn upload_commit(
        &mut self,
        profile_id: &str,
        upload_id: &str,
    ) -> Result<FileEntry, ExecutorError> {
        let Some(session) = self.uploads.get(upload_id).cloned() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "upload session not found",
            ));
        };
        if session.received_bytes != session.expected_size {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "upload is incomplete",
            ));
        }
        let target_path = {
            let grant = self.grant_mut(profile_id, &session.grant_id, true)?;
            let candidate = grant.confinement.resolve_new(
                "upload_commit",
                &session.parent_rel,
                &session.target_name,
            )?;
            resolve_clash_path(&candidate)
        };
        fs::rename(&session.part_path, &target_path).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("commit rename failed: {err}"),
            )
        })?;
        self.uploads.remove(upload_id);
        let grant = self.grant_mut(profile_id, &session.grant_id, false)?;
        let rel = target_path
            .strip_prefix(grant.confinement.root())
            .unwrap_or(&target_path)
            .to_string_lossy()
            .replace('\\', "/");
        let name = target_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(session.target_name);
        Ok(FileEntry {
            name,
            relative_path: rel,
            is_dir: false,
            size: session.expected_size,
        })
    }

    /// Renames an entry inside the grant (`from_rel` -> `dest_parent_rel/new_name`).
    pub fn rename(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        from_rel: &str,
        dest_parent_rel: &str,
        new_name: &str,
    ) -> Result<FileEntry, ExecutorError> {
        let grant = self.grant_mut(profile_id, grant_id, true)?;
        let src_real = grant.confinement.resolve_existing("rename", from_rel)?;
        let dst = grant
            .confinement
            .resolve_new("rename", dest_parent_rel, new_name)?;
        if dst.exists() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NameExists,
                "destination name already exists",
            ));
        }
        fs::rename(&src_real, &dst).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("rename failed: {err}"),
            )
        })?;
        let meta = fs::metadata(&dst).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                format!("stat failed: {err}"),
            )
        })?;
        let rel = dst
            .strip_prefix(grant.confinement.root())
            .unwrap_or(&dst)
            .to_string_lossy()
            .replace('\\', "/");
        Ok(FileEntry {
            name: new_name.to_owned(),
            relative_path: rel,
            is_dir: meta.is_dir(),
            size: meta.len(),
        })
    }

    /// Produces a `PromptAttachment` for passing a confined file to an agent session.
    pub fn send_to_agent(
        &mut self,
        profile_id: &str,
        grant_id: &str,
        session_id: &str,
        rel_path: &str,
        has_sessions_write: bool,
    ) -> Result<AgentFileAttachment, ExecutorError> {
        if !has_sessions_write {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "sessions.write permission is required to attach files to an agent session",
            ));
        }
        let entry = self.stat(profile_id, grant_id, rel_path)?;
        if entry.is_dir {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "cannot attach a directory directly to an agent prompt",
            ));
        }
        let mime_type = guess_mime(&entry.name).to_owned();
        Ok(AgentFileAttachment {
            session_id: session_id.to_owned(),
            uri: format!("roxd-file://{grant_id}/{}", entry.relative_path),
            name: entry.name,
            mime_type,
            size: entry.size,
        })
    }

    /// Background task `upload-gc`: removes abandoned upload part files older than 24h.
    pub fn run_upload_gc(&mut self, now_ms: u64) -> usize {
        const MAX_AGE_MS: u64 = 24 * 60 * 60 * 1000;
        let stale: Vec<String> = self
            .uploads
            .iter()
            .filter(|(_, s)| now_ms.saturating_sub(s.created_at_ms) >= MAX_AGE_MS)
            .map(|(id, _)| id.clone())
            .collect();
        let mut removed = 0;
        for id in stale {
            if let Some(session) = self.uploads.remove(&id) {
                let _ = fs::remove_file(&session.part_path);
                removed += 1;
            }
        }
        removed
    }

    /// Disables the package: revokes all active directory grants and deletes staged `.part`
    /// files while leaving user files in granted directories untouched.
    pub fn disable(&mut self) {
        self.enabled = false;
        for grant in self.grants.values_mut() {
            grant.active = false;
        }
        let sessions: Vec<UploadSession> = self.uploads.values().cloned().collect();
        self.uploads.clear();
        for session in sessions {
            let _ = fs::remove_file(&session.part_path);
        }
    }

    /// Re-enables the package without reviving previously revoked grant IDs.
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Deletes all package-owned state (`delete-data`) without touching user files on disk.
    pub fn delete_data(&mut self) {
        self.disable();
        self.grants.clear();
        self.last_folder_kv.clear();
    }

    pub fn last_folder(&self, profile_id: &str, grant_id: &str) -> Option<&str> {
        self.last_folder_kv
            .get(&format!("{profile_id}:{grant_id}"))
            .map(String::as_str)
    }

    pub fn denied_audit(&self, grant_id: &str) -> Vec<DeniedAuditRecord> {
        self.grants
            .get(grant_id)
            .map(|g| g.confinement.denied_audit().to_vec())
            .unwrap_or_default()
    }
}

/// Resolves name collisions as `name (1).ext`, `name (2).ext`, matching upstream `mutations.ts`.
pub fn resolve_clash_path(candidate: &Path) -> PathBuf {
    if !candidate.exists() {
        return candidate.to_path_buf();
    }
    let parent = candidate.parent().unwrap_or_else(|| Path::new("."));
    let stem = candidate
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let ext = candidate
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for idx in 1..=999 {
        let next = parent.join(format!("{stem} ({idx}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    candidate.to_path_buf()
}

fn guess_mime(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("txt" | "md" | "rs" | "ts" | "tsx" | "js" | "toml" | "yaml" | "yml") => "text/plain",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod test;
