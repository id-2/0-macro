//! Curator draft queue intake from verified external indexes (v0.2, D16).
//!
//! Security invariants:
//! - An external index is verified cryptographically via [`verify_signed_index`] against explicit
//!   trust anchors before any entry is extracted.
//! - Extracted records are strictly `Draft` candidates: they carry `installable = false` and never
//!   mutate the main Marketplace index, `extension_releases`, or `extension_packages`.
//! - Promoting a draft into the published Marketplace requires the full curator release chain
//!   (provenance, permissions, build, tests, l10n, human curator decision, and signing).

use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::digest::{ContentHash, Sha256Hex};
use crate::error::CatalogError;
use crate::model::{Index, ReleaseState, SignatureEnvelope, TrustDomain, TrustRoots};
use crate::signature::TrustAnchor;
use crate::verify::{VerifyContext, verify_signed_index};

/// Closed status of a curator draft queue item. Notice `Published` does NOT exist here:
/// the queue can never auto-publish or mark an entry installable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CuratorDraftState {
    /// Queued for human curator review; never installable.
    Draft,
    /// Dismissed by a curator; never installable.
    Dismissed,
}

/// One draft candidate extracted from a verified external index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CuratorDraftCandidate {
    /// External catalog id from the verified index.
    pub source_catalog_id: String,
    /// HTTPS source URL where the external index was fetched.
    pub source_url: String,
    /// Sequence of the verified external index.
    pub source_sequence: u64,
    /// SHA-256 of the verified external index bytes.
    pub index_sha256: Sha256Hex,
    /// Package id proposed for curation.
    pub package_id: String,
    /// Version proposed for curation.
    pub version: String,
    /// Content hash declared by the external release.
    pub content_hash: ContentHash,
    /// Sorted capability names declared by the external release.
    pub permissions: Vec<String>,
    /// Always `CuratorDraftState::Draft` on extraction.
    pub state: CuratorDraftState,
    /// Structurally fixed to `false`: queue entries are never installable.
    pub installable: bool,
    /// Extraction timestamp.
    pub proposed_at: DateTime<Utc>,
}

/// Verify an external index + detached signature against explicit `trust_roots` and extract
/// `CuratorDraftState::Draft` candidates for the curator queue. Revoked releases in the external
/// index are skipped. Never returns any installable or published record.
///
/// # Errors
///
/// Returns [`CatalogError`] if the signature, trust anchor, expiry, schema, or structure fails.
pub fn extract_verified_drafts(
    source_url: &str,
    index_bytes: &[u8],
    envelope: &SignatureEnvelope,
    trust_roots: &TrustRoots,
    accepted_domains: &[TrustDomain],
    now: DateTime<Utc>,
    filter_package: Option<&str>,
) -> Result<(Index, Vec<CuratorDraftCandidate>), CatalogError> {
    if !source_url.starts_with("https://") || source_url.len() > 2048 {
        return Err(CatalogError::SchemaInvalid(
            "external index sourceUrl must be an https URL".to_owned(),
        ));
    }

    let mut anchors = Vec::with_capacity(trust_roots.keys.len());
    for root in &trust_roots.keys {
        anchors.push(TrustAnchor::from_root(root.clone())?);
    }

    let ctx = VerifyContext {
        anchors: &anchors,
        accepted_domains,
        now,
        min_sequence: 1,
        previous: None,
    };
    let verified_index = verify_signed_index(index_bytes, envelope, &ctx)?;
    let index_sha256 = Sha256Hex::digest(index_bytes);

    let mut drafts = Vec::new();
    for pkg in &verified_index.packages {
        if let Some(wanted) = filter_package
            && pkg.id != wanted
        {
            continue;
        }
        for rel in &pkg.releases {
            if rel.state != ReleaseState::Published {
                continue;
            }
            drafts.push(CuratorDraftCandidate {
                source_catalog_id: verified_index.catalog_id.clone(),
                source_url: source_url.to_owned(),
                source_sequence: verified_index.sequence,
                index_sha256: index_sha256.clone(),
                package_id: pkg.id.clone(),
                version: rel.version.clone(),
                content_hash: rel.content_hash.clone(),
                permissions: rel.permissions.clone(),
                state: CuratorDraftState::Draft,
                installable: false,
                proposed_at: now,
            });
        }
    }

    Ok((verified_index, drafts))
}
