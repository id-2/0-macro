//! Server module of `rox.ext-catalog-sources` (D16, Wave-1 label `rox.ext.catalog-sources`, release 0.1.1).
//!
//! Imports verified external extension indexes ONLY into the curator drafts
//! queue. Performs cryptographic Ed25519 detached signature verification over
//! raw index bytes against a pinned public key before parsing or staging any
//! draft. Cannot auto-publish, cannot install packages, and disabling this
//! module leaves the main Rox Marketplace storefront intact.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-plugin-market-bundle` (MIT,
//! commit `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.ext-catalog-sources/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const PACKAGE_ID: &str = "rox.ext-catalog-sources";
pub const VERSION: &str = "0.1.1";
pub const HANDLERS: &[&str] = &["toolCatalogSourcesRead", "refreshSources"];
pub const DEFAULT_MAX_INDEX_BYTES: usize = 8 * 1024 * 1024;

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSourceConfig {
    pub url: String,
    pub public_key_base64: String,
    pub title: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DraftStatus {
    /// The ONLY status D16 may ever create. Publishing requires a separate curator workflow.
    Draft,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuratorDraft {
    pub draft_id: String,
    pub status: DraftStatus,
    pub package_id: String,
    pub version: String,
    pub title: String,
    pub source_url: String,
    pub content_sha256: String,
    pub signing_key_id: String,
    pub staged_at_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalIndexDocument {
    pub format_version: u32,
    pub entries: Vec<ExternalIndexEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalIndexEntry {
    pub package_id: String,
    pub version: String,
    pub title: String,
    pub license: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditDenyEvent {
    pub decision: String,
    pub code: String,
    pub source_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Host port for D16. Deliberately exposes ONLY `stage_curator_draft` — never
/// publish, never install, never mutate the core Rox Marketplace storefront.
pub trait CatalogSourcesHost {
    fn now_secs(&self) -> u64;
    fn is_curator(&self) -> bool;
    fn has_permission(&self, capability: &str) -> bool;
    fn max_index_bytes(&self) -> usize;
    fn configured_sources(&self) -> Vec<CatalogSourceConfig>;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Download raw index bytes and optional detached signature bytes (no redirects).
    fn fetch_signed_index(&mut self, url: &str)
    -> Result<(Vec<u8>, Option<Vec<u8>>), PackageError>;

    /// Append a verified draft into the core curator drafts queue.
    fn stage_curator_draft(&mut self, draft: CuratorDraft) -> Result<(), PackageError>;

    /// List drafts currently in the curator queue (read-only).
    fn list_curator_drafts(&self) -> Vec<CuratorDraft>;

    /// Record an audit denial without including raw untrusted index content.
    fn record_audit_deny(&mut self, event: AuditDenyEvent);
}

/// Strictly validates external index URLs: HTTPS only (or `http://127.0.0.1:` for local test harness),
/// no embedded credentials, no `#` fragment.
pub fn validate_source_url(raw: &str, allow_loopback_http: bool) -> Result<String, PackageError> {
    let trimmed = raw.trim();
    if trimmed.contains('#') {
        return Err(PackageError::new(
            "catalog-sources/invalid-url",
            "URL fragment is not allowed",
        ));
    }
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if allow_loopback_http && let Some(r) = trimmed.strip_prefix("http://127.0.0.1:") {
        r
    } else {
        return Err(PackageError::new(
            "catalog-sources/invalid-url",
            "index URL must use https://",
        ));
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(PackageError::new(
            "catalog-sources/invalid-url",
            "URL must not contain credentials or empty host",
        ));
    }
    Ok(trimmed.to_owned())
}

/// Verifies a detached Ed25519 signature (64 raw bytes or base64-encoded 64 bytes)
/// over raw `index_bytes` against `public_key_base64`. Returns `(content_sha256, key_id)`.
pub fn verify_detached_ed25519(
    index_bytes: &[u8],
    sig_bytes: &[u8],
    public_key_base64: &str,
) -> Result<(String, String), PackageError> {
    let pk_raw = B64.decode(public_key_base64.trim()).map_err(|_| {
        PackageError::new("catalog-sources/key-mismatch", "invalid base64 public key")
    })?;
    let pk_arr: [u8; 32] = pk_raw.try_into().map_err(|_| {
        PackageError::new(
            "catalog-sources/key-mismatch",
            "public key must be 32 bytes",
        )
    })?;
    let verifying_key = VerifyingKey::from_bytes(&pk_arr).map_err(|_| {
        PackageError::new("catalog-sources/key-mismatch", "invalid Ed25519 public key")
    })?;

    let decoded_sig: Vec<u8> = if sig_bytes.len() == 64 {
        sig_bytes.to_vec()
    } else {
        let text = std::str::from_utf8(sig_bytes).map_err(|_| {
            PackageError::new("catalog-sources/signature-invalid", "malformed signature")
        })?;
        B64.decode(text.trim()).map_err(|_| {
            PackageError::new(
                "catalog-sources/signature-invalid",
                "invalid base64 signature",
            )
        })?
    };
    let sig_arr: [u8; 64] = decoded_sig.try_into().map_err(|_| {
        PackageError::new(
            "catalog-sources/signature-invalid",
            "signature must be 64 bytes",
        )
    })?;
    let signature = Signature::from_bytes(&sig_arr);

    verifying_key.verify(index_bytes, &signature).map_err(|_| {
        PackageError::new(
            "catalog-sources/signature-invalid",
            "Ed25519 signature verification failed",
        )
    })?;

    let content_sha256 = format!("sha256:{}", hex::encode(Sha256::digest(index_bytes)));
    let key_id = hex::encode(&Sha256::digest(pk_arr)[..8]);
    Ok((content_sha256, key_id))
}

pub struct CatalogSources;

impl CatalogSources {
    /// Imports a verified external index ONLY into the curator drafts queue.
    pub fn import_index<H: CatalogSourcesHost>(
        host: &mut H,
        source_url: &str,
        allow_loopback_http: bool,
    ) -> Result<Vec<CuratorDraft>, PackageError> {
        let validated_url = validate_source_url(source_url, allow_loopback_http)?;
        if !host.is_curator() {
            host.record_audit_deny(AuditDenyEvent {
                decision: "deny".to_owned(),
                code: "catalog-sources/not-curator".to_owned(),
                source_url: validated_url,
            });
            return Err(PackageError::new(
                "catalog-sources/not-curator",
                "only a curator may import external index drafts",
            ));
        }
        if !host.has_permission("network.connect") {
            return Err(PackageError::new(
                "permission_denied",
                "network.connect permission required",
            ));
        }

        let source = host
            .configured_sources()
            .into_iter()
            .find(|s| s.url == validated_url)
            .ok_or_else(|| {
                PackageError::new(
                    "catalog-sources/unknown-source",
                    "source URL is not configured",
                )
            })?;

        let (index_bytes, maybe_sig) = host.fetch_signed_index(&validated_url)?;
        if index_bytes.len() > host.max_index_bytes() {
            host.record_audit_deny(AuditDenyEvent {
                decision: "deny".to_owned(),
                code: "catalog-sources/too-large".to_owned(),
                source_url: validated_url,
            });
            return Err(PackageError::new(
                "catalog-sources/too-large",
                "index payload exceeds max-index-bytes",
            ));
        }

        let Some(sig_bytes) = maybe_sig else {
            host.record_audit_deny(AuditDenyEvent {
                decision: "deny".to_owned(),
                code: "catalog-sources/signature-missing".to_owned(),
                source_url: validated_url,
            });
            return Err(PackageError::new(
                "catalog-sources/signature-missing",
                "detached signature is missing",
            ));
        };

        let (content_sha256, signing_key_id) =
            match verify_detached_ed25519(&index_bytes, &sig_bytes, &source.public_key_base64) {
                Ok(pair) => pair,
                Err(err) => {
                    host.record_audit_deny(AuditDenyEvent {
                        decision: "deny".to_owned(),
                        code: err.code.to_owned(),
                        source_url: validated_url,
                    });
                    return Err(err);
                }
            };

        let doc: ExternalIndexDocument = serde_json::from_slice(&index_bytes).map_err(|_| {
            PackageError::new("catalog-sources/invalid-index", "malformed index JSON")
        })?;
        if doc.format_version != 1 {
            return Err(PackageError::new(
                "catalog-sources/invalid-index",
                "unsupported index formatVersion",
            ));
        }

        let now = host.now_secs();
        let mut staged = Vec::with_capacity(doc.entries.len());
        for entry in doc.entries {
            let draft_id = format!(
                "draft:{}:{}@{}",
                signing_key_id, entry.package_id, entry.version
            );
            let draft = CuratorDraft {
                draft_id,
                status: DraftStatus::Draft,
                package_id: entry.package_id,
                version: entry.version,
                title: entry.title,
                source_url: validated_url.clone(),
                content_sha256: content_sha256.clone(),
                signing_key_id: signing_key_id.clone(),
                staged_at_secs: now,
            };
            host.stage_curator_draft(draft.clone())?;
            staged.push(draft);
        }

        let meta_key = format!("sources/{signing_key_id}");
        host.storage_set(
            &meta_key,
            json!({
                "sourceUrl": validated_url,
                "contentSha256": content_sha256,
                "fetchedAtSecs": now,
                "stagedCount": staged.len()
            }),
        )?;

        Ok(staged)
    }

    /// Read-only agent tool handler (`catalog-sources-read`).
    pub fn tool_read<H: CatalogSourcesHost>(host: &H, source_filter: Option<&str>) -> Value {
        let sources = host.configured_sources();
        let drafts: Vec<CuratorDraft> = host
            .list_curator_drafts()
            .into_iter()
            .filter(|d| source_filter.is_none_or(|f| d.source_url == f))
            .collect();
        json!({
            "sources": sources,
            "drafts": drafts,
        })
    }

    /// Clears only this extension's own sync metadata; never touches core Marketplace or curator queue.
    pub fn delete_data<H: CatalogSourcesHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("sources/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: CatalogSourcesHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_permission("network.connect") {
            issues.push(DiagnosticIssue {
                code: "missing_network_permission".to_owned(),
                message_key: "diag_no_network".to_owned(),
            });
        }
        if host
            .configured_sources()
            .iter()
            .any(|s| validate_source_url(&s.url, false).is_err())
        {
            issues.push(DiagnosticIssue {
                code: "invalid_source_url".to_owned(),
                message_key: "diag_invalid_source_url".to_owned(),
            });
        }
        issues
    }
}
