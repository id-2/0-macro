//! Server module of `rox.office-readonly` (D23, current release 0.1.1).
//!
//! Validates DOCX, XLSX, and PPTX formats, computes SHA-256 source integrity
//! digests, guarantees read-only mode (`can_edit = false`, `sync_session = None`,
//! zero write paths), and routes unsupported platforms or renderer failures to
//! the configured fallback mode (`pdf` or `download`) without modifying source
//! files.
//!
//! Adapted from `@deepseek-ai/dsh-office-frame-forwarding-bundle` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.office-readonly/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const PACKAGE_ID: &str = "rox.office-readonly";
pub const VERSION: &str = "0.1.1";
pub const HANDLERS: &[&str] = &["toolOfficeInspectReadonly"];

/// OOXML ZIP magic header (`PK\x03\x04`).
const ZIP_MAGIC: &[u8; 4] = b"PK\x03\x04";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OfficeFormat {
    Docx,
    Xlsx,
    Pptx,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerPlatform {
    Web,
    Desktop,
    Ios,
    Android,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FallbackMode {
    Pdf,
    Download,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RenderStrategy {
    RoxDocxReadonly,
    RoxXlsxReadonly,
    RoxPptxReadonly,
    FallbackPdf,
    FallbackDownload,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficeFileRecord {
    pub id: String,
    pub filename: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadonlyPreviewPlan {
    pub document_id: String,
    pub filename: String,
    pub format: OfficeFormat,
    /// Always `false`: this extension never opens an editable session.
    pub can_edit: bool,
    /// Always `false`: never calls `initializeDocxSync` or any write sync session.
    pub sync_session_enabled: bool,
    pub strategy: RenderStrategy,
    pub fallback_reason: Option<String>,
    pub source_sha256: String,
    pub byte_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Strictly read-only host port: deliberately exposes NO write, save, or sync methods.
pub trait OfficeReadonlyHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn fallback_mode(&self) -> FallbackMode;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Fetch immutable document bytes by id (never creates a sync session or mutates source).
    fn read_document_bytes(&mut self, document_id: &str) -> Result<OfficeFileRecord, PackageError>;
}

pub fn detect_office_format(filename: &str, bytes: &[u8]) -> Result<OfficeFormat, PackageError> {
    if bytes.len() < 4 || &bytes[..4] != ZIP_MAGIC {
        return Err(PackageError::new(
            "unsupported_format",
            "file does not carry an OOXML ZIP signature",
        ));
    }
    let lower = filename.trim().to_ascii_lowercase();
    if lower.ends_with(".docx") {
        Ok(OfficeFormat::Docx)
    } else if lower.ends_with(".xlsx") {
        Ok(OfficeFormat::Xlsx)
    } else if lower.ends_with(".pptx") {
        Ok(OfficeFormat::Pptx)
    } else {
        Err(PackageError::new(
            "unsupported_format",
            "only .docx, .xlsx, and .pptx files are supported",
        ))
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

pub fn choose_strategy(
    format: OfficeFormat,
    platform: ViewerPlatform,
    fallback: FallbackMode,
    engine_failed: bool,
) -> (RenderStrategy, Option<String>) {
    let platform_supported = matches!(platform, ViewerPlatform::Web | ViewerPlatform::Desktop);
    if !platform_supported || engine_failed {
        let strategy = match fallback {
            FallbackMode::Pdf => RenderStrategy::FallbackPdf,
            FallbackMode::Download => RenderStrategy::FallbackDownload,
        };
        let reason = if !platform_supported {
            "error_unsupported_platform".to_owned()
        } else {
            "error_render_failed".to_owned()
        };
        return (strategy, Some(reason));
    }
    let native = match format {
        OfficeFormat::Docx => RenderStrategy::RoxDocxReadonly,
        OfficeFormat::Xlsx => RenderStrategy::RoxXlsxReadonly,
        OfficeFormat::Pptx => RenderStrategy::RoxPptxReadonly,
    };
    (native, None)
}

pub struct OfficeReadonly;

impl OfficeReadonly {
    pub fn open_preview<H: OfficeReadonlyHost>(
        host: &mut H,
        document_id: &str,
        platform: ViewerPlatform,
        engine_failed: bool,
    ) -> Result<ReadonlyPreviewPlan, PackageError> {
        if !host.has_permission("documents.read") && !host.has_permission("files.read") {
            return Err(PackageError::new(
                "permission_denied",
                "documents.read or files.read permission is required",
            ));
        }
        let file = host.read_document_bytes(document_id)?;
        let format = detect_office_format(&file.filename, &file.bytes)?;
        let digest = sha256_hex(&file.bytes);
        let (strategy, fallback_reason) =
            choose_strategy(format, platform, host.fallback_mode(), engine_failed);

        let plan = ReadonlyPreviewPlan {
            document_id: file.id,
            filename: file.filename,
            format,
            can_edit: false,
            sync_session_enabled: false,
            strategy,
            fallback_reason,
            source_sha256: digest,
            byte_len: file.bytes.len(),
        };

        host.storage_set(
            &format!("office/last/{}", plan.document_id),
            json!({
                "filename": plan.filename,
                "format": plan.format,
                "sourceSha256": plan.source_sha256,
                "strategy": plan.strategy,
                "canEdit": false,
                "syncSessionEnabled": false,
            }),
        )?;

        Ok(plan)
    }

    pub fn tool_inspect<H: OfficeReadonlyHost>(
        host: &mut H,
        input: &Value,
    ) -> Result<Value, PackageError> {
        let document_id = input
            .get("documentId")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "documentId is required"))?;
        let platform = match input.get("platform").and_then(Value::as_str) {
            Some("desktop") => ViewerPlatform::Desktop,
            Some("ios") => ViewerPlatform::Ios,
            Some("android") => ViewerPlatform::Android,
            _ => ViewerPlatform::Web,
        };
        let plan = Self::open_preview(host, document_id, platform, false)?;
        Ok(json!(plan))
    }

    /// Delete-data removes only extension preview history; NEVER touches source documents.
    pub fn delete_data<H: OfficeReadonlyHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("office/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: OfficeReadonlyHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_permission("documents.read") && !host.has_permission("files.read") {
            issues.push(DiagnosticIssue {
                code: "missing_read_permission".to_owned(),
                message_key: "diag_no_read_permission".to_owned(),
            });
        }
        issues
    }
}
