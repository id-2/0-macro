//! Path confinement for the `roxd` `files` executor adapter.
//!
//! Ported rules from `xMinor-1/bb-plugins` (`plugins/file-manager/src/root.ts`, MIT,
//! Copyright (c) 2026 Foma): every path reaching the filesystem passes through
//! `resolve_existing`, `resolve_existing_dir`, or `resolve_new`, all of which
//! call `std::fs::canonicalize` BEFORE checking the granted directory prefix.

use super::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// One audit record emitted when the files adapter denies an operation.
/// Never carries file contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeniedAuditRecord {
    pub operation: String,
    pub code: ExecutorErrorCode,
    pub target_hint: String,
}

/// Realpath-confined directory root bound to a single granted directory on a machine.
#[derive(Debug, Clone)]
pub struct FilesConfinement {
    root_real: PathBuf,
    audit_denied: Vec<DeniedAuditRecord>,
}

impl FilesConfinement {
    /// Canonicalizes and binds a granted directory.
    pub fn new(granted_dir: impl AsRef<Path>) -> Result<Self, ExecutorError> {
        let root_real = fs::canonicalize(granted_dir.as_ref()).map_err(|err| {
            ExecutorError::new(
                ExecutorErrorCode::NotFound,
                format!("granted directory unavailable: {err}"),
            )
        })?;
        if !root_real.is_dir() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotADirectory,
                "granted path is not a directory",
            ));
        }
        Ok(Self {
            root_real,
            audit_denied: Vec::new(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root_real
    }

    pub fn denied_audit(&self) -> &[DeniedAuditRecord] {
        &self.audit_denied
    }

    pub fn record_denied(
        &mut self,
        operation: &str,
        code: ExecutorErrorCode,
        target_hint: impl Into<String>,
    ) {
        self.audit_denied.push(DeniedAuditRecord {
            operation: operation.to_owned(),
            code,
            target_hint: target_hint.into(),
        });
    }

    /// Validates one single filename component.
    pub fn validate_name(name: &str) -> Result<&str, ExecutorError> {
        if name.is_empty() || name == "." || name == ".." {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidName,
                "name must not be empty, '.' or '..'",
            ));
        }
        if name.contains('/') || name.contains('\\') || name.contains('\0') {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidName,
                "name must not contain path separators or NUL",
            ));
        }
        if name.bytes().any(|b| b < 0x20) {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidName,
                "name must not contain control characters",
            ));
        }
        if name.len() > 255 {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidName,
                "name exceeds 255 UTF-8 bytes",
            ));
        }
        Ok(name)
    }

    /// Checks that a canonicalized path is equal to or inside `root_real`.
    pub fn assert_inside(&self, candidate: &Path) -> Result<PathBuf, ExecutorError> {
        if candidate == self.root_real || candidate.starts_with(&self.root_real) {
            Ok(candidate.to_path_buf())
        } else {
            Err(ExecutorError::new(
                ExecutorErrorCode::PathEscape,
                "resolved path escapes granted directory",
            ))
        }
    }

    /// Lexically joins a relative path under `root_real`, rejecting absolute paths and `..` escapes.
    fn lexical_join(&self, rel: &str) -> Result<PathBuf, ExecutorError> {
        if rel.is_empty() || rel == "." {
            return Ok(self.root_real.clone());
        }
        let rel_path = Path::new(rel);
        if rel_path.is_absolute() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PathEscape,
                "absolute paths are not permitted outside the grant",
            ));
        }
        let mut out = self.root_real.clone();
        for comp in rel_path.components() {
            match comp {
                Component::Normal(seg) => out.push(seg),
                Component::CurDir => {}
                Component::ParentDir => {
                    if out == self.root_real {
                        return Err(ExecutorError::new(
                            ExecutorErrorCode::PathEscape,
                            "path escapes granted directory via parent segment",
                        ));
                    }
                    out.pop();
                }
                Component::RootDir | Component::Prefix(_) => {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PathEscape,
                        "absolute path prefix is not permitted",
                    ));
                }
            }
        }
        self.assert_inside(&out)
    }

    /// Resolves an existing file or directory by canonicalizing it BEFORE the prefix check.
    /// Any symlink pointing outside the granted directory fails with `PathEscape`.
    pub fn resolve_existing(
        &mut self,
        operation: &str,
        rel: &str,
    ) -> Result<PathBuf, ExecutorError> {
        let joined = match self.lexical_join(rel) {
            Ok(path) => path,
            Err(err) => {
                self.record_denied(operation, err.code, rel);
                return Err(err);
            }
        };
        let real = match fs::canonicalize(&joined) {
            Ok(path) => path,
            Err(err) => {
                let code = if err.kind() == std::io::ErrorKind::NotFound {
                    ExecutorErrorCode::NotFound
                } else {
                    ExecutorErrorCode::InvalidInput
                };
                return Err(ExecutorError::new(
                    code,
                    format!("cannot resolve path: {err}"),
                ));
            }
        };
        match self.assert_inside(&real) {
            Ok(path) => Ok(path),
            Err(err) => {
                self.record_denied(operation, err.code, rel);
                Err(err)
            }
        }
    }

    /// Resolves an existing directory inside the grant.
    pub fn resolve_existing_dir(
        &mut self,
        operation: &str,
        rel: &str,
    ) -> Result<PathBuf, ExecutorError> {
        let real = self.resolve_existing(operation, rel)?;
        if !real.is_dir() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotADirectory,
                "target path is not a directory",
            ));
        }
        Ok(real)
    }

    /// Resolves a destination path `(parent_rel, child_name)` where `parent_rel` must
    /// already exist and canonicalize inside the grant, and `child_name` is validated.
    /// If the destination already exists as a symlink pointing outside, rejects with `PathEscape`.
    pub fn resolve_new(
        &mut self,
        operation: &str,
        parent_rel: &str,
        child_name: &str,
    ) -> Result<PathBuf, ExecutorError> {
        Self::validate_name(child_name)?;
        let parent_real = self.resolve_existing_dir(operation, parent_rel)?;
        let candidate = parent_real.join(child_name);
        if let Ok(meta) = fs::symlink_metadata(&candidate)
            && meta.file_type().is_symlink()
        {
            match fs::canonicalize(&candidate) {
                Ok(target) => {
                    if let Err(err) = self.assert_inside(&target) {
                        self.record_denied(
                            operation,
                            err.code,
                            format!("{parent_rel}/{child_name}"),
                        );
                        return Err(err);
                    }
                }
                Err(_) => {
                    self.record_denied(
                        operation,
                        ExecutorErrorCode::PathEscape,
                        format!("{parent_rel}/{child_name}"),
                    );
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PathEscape,
                        "dangling symlink destination refused",
                    ));
                }
            }
        }
        Ok(candidate)
    }

    /// Computes a lower-case hex SHA-256 revision digest of bytes.
    pub fn sha256_hex(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }
}
