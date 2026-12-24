//! Personal declarative extension drafts (U18).
//!
//! Enforces:
//! - At most [`MAX_DRAFTS_PER_USER`] active drafts per user.
//! - TTL between 1 and [`MAX_DRAFT_TTL_HOURS`] hours (default 24h).
//! - Declarative-only manifests (no bundled code execution, no `handler` fields).
//! - Explicit preview consent before persisting or rendering a draft.

use chrono::{DateTime, Duration, Utc};
use extension_manifest::{Contribution, Execution, ExtensionManifest, decode_manifest};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::models::{PortError, UserId};

/// Maximum number of active (non-expired) drafts one user may hold.
pub const MAX_DRAFTS_PER_USER: usize = 5;

/// Maximum lifetime of a draft in hours.
pub const MAX_DRAFT_TTL_HOURS: i64 = 24;

/// Default lifetime of a draft in hours when omitted.
pub const DEFAULT_DRAFT_TTL_HOURS: i64 = 24;

/// One row of `extension_drafts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftRecord {
    /// Draft id.
    pub id: Uuid,
    /// Owning user id.
    pub user_id: UserId,
    /// Package id from the validated manifest.
    pub package_id: String,
    /// Validated declarative-only manifest JSON.
    pub manifest_json: serde_json::Value,
    /// Expiry instant (at most 24h from creation).
    pub expires_at: DateTime<Utc>,
    /// Creation instant.
    pub created_at: DateTime<Utc>,
}

/// Request to create a personal declarative draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftRequest {
    /// Proposed manifest JSON.
    pub manifest_json: serde_json::Value,
    /// Requested TTL in hours (`1..=24`; defaults to 24).
    pub ttl_hours: Option<i64>,
    /// Explicit consent from the user to preview the declarative draft.
    pub preview_consent: bool,
}

/// Why a draft request was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DraftError {
    /// User already holds [`MAX_DRAFTS_PER_USER`] active drafts.
    #[error("draft limit reached (maximum {MAX_DRAFTS_PER_USER} active drafts)")]
    LimitReached,
    /// Requested TTL is outside `1..=24` hours.
    #[error("draft TTL must be between 1 and {MAX_DRAFT_TTL_HOURS} hours")]
    TtlExceeded,
    /// Manifest includes code execution or a non-declarative contribution.
    #[error("draft must be declarative-only: {reason}")]
    NotDeclarativeOnly {
        /// Human-readable reason naming the disallowed field.
        reason: String,
    },
    /// User has not consented to preview this draft.
    #[error("preview consent is required before saving a draft")]
    PreviewConsentRequired,
    /// Manifest failed `extension_manifest::decode_manifest`.
    #[error("invalid manifest: {0:?}")]
    InvalidManifest(Vec<String>),
}

/// Storage port for `extension_drafts`.
pub trait DraftStore: Send + Sync {
    /// Count active (unexpired) drafts belonging to `user`.
    fn count_active(
        &self,
        user: &UserId,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<usize, PortError>> + Send;

    /// Persist a validated draft row.
    fn insert(&self, draft: &DraftRecord) -> impl Future<Output = Result<(), PortError>> + Send;

    /// List active drafts for `user`.
    fn list_active(
        &self,
        user: &UserId,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<DraftRecord>, PortError>> + Send;
}

/// Verify the user has room for another active draft.
///
/// # Errors
///
/// Returns [`DraftError::LimitReached`] when `active_count >= MAX_DRAFTS_PER_USER`.
pub fn check_draft_quota(active_count: usize) -> Result<(), DraftError> {
    if active_count >= MAX_DRAFTS_PER_USER {
        Err(DraftError::LimitReached)
    } else {
        Ok(())
    }
}

/// Clamp and validate draft TTL hours (`1..=24`).
///
/// # Errors
///
/// Returns [`DraftError::TtlExceeded`] when outside `1..=MAX_DRAFT_TTL_HOURS`.
pub fn validate_draft_ttl(requested_hours: Option<i64>) -> Result<i64, DraftError> {
    let hours = requested_hours.unwrap_or(DEFAULT_DRAFT_TTL_HOURS);
    if (1..=MAX_DRAFT_TTL_HOURS).contains(&hours) {
        Ok(hours)
    } else {
        Err(DraftError::TtlExceeded)
    }
}

/// Decode and enforce that a draft manifest executes no code.
///
/// Allows only `Execution::Declarative {}` and contributions that carry no
/// `handler` (declarative `panel.view`, `slot.view`, static `styleSlot.tokens`,
/// `contentTransform`, `agentSkill`, `agentInstructions`, `mcpServer`).
///
/// # Errors
///
/// Returns [`DraftError::InvalidManifest`] or [`DraftError::NotDeclarativeOnly`].
pub fn validate_declarative_manifest(
    manifest_json: &serde_json::Value,
) -> Result<ExtensionManifest, DraftError> {
    let manifest = decode_manifest(manifest_json).map_err(|problems| {
        DraftError::InvalidManifest(
            problems
                .into_iter()
                .map(|p| p.code.as_str().to_owned())
                .collect(),
        )
    })?;
    if !matches!(manifest.execution, Execution::Declarative {}) {
        return Err(DraftError::NotDeclarativeOnly {
            reason: "execution.kind must be declarative".to_owned(),
        });
    }
    for contribution in &manifest.contributions {
        if has_code_handler(contribution) {
            return Err(DraftError::NotDeclarativeOnly {
                reason: format!(
                    "contribution '{}' declares a code handler",
                    contribution.id()
                ),
            });
        }
    }
    Ok(manifest)
}

fn has_code_handler(contribution: &Contribution) -> bool {
    match contribution {
        Contribution::Panel { handler, .. }
        | Contribution::Slot { handler, .. }
        | Contribution::StyleSlot { handler, .. }
        | Contribution::ChatCard { handler, .. } => handler.is_some(),
        Contribution::ObjectAction { .. }
        | Contribution::Command { .. }
        | Contribution::SettingsPage { .. }
        | Contribution::EventHandler { .. }
        | Contribution::AgentTool { .. }
        | Contribution::BackgroundTask { .. }
        | Contribution::ExecutorAdapter { .. }
        | Contribution::BeforeToolCallAdvisor { .. }
        | Contribution::SidebarGroup { .. }
        | Contribution::ComposerSource { .. }
        | Contribution::DocumentProvider { .. } => true,
        Contribution::ContentTransform { .. }
        | Contribution::AgentSkill { .. }
        | Contribution::AgentInstructions { .. }
        | Contribution::McpServer { .. }
        | Contribution::Theme { .. } => false,
    }
}

/// Validate a draft request and build the [`DraftRecord`] to persist.
///
/// # Errors
///
/// Returns [`DraftError`] if preview consent is absent, quota is exceeded,
/// TTL is out of range, or the manifest is invalid or non-declarative.
pub fn build_draft_record(
    user: &UserId,
    request: DraftRequest,
    active_count: usize,
    now: DateTime<Utc>,
) -> Result<DraftRecord, DraftError> {
    if !request.preview_consent {
        return Err(DraftError::PreviewConsentRequired);
    }
    check_draft_quota(active_count)?;
    let ttl_hours = validate_draft_ttl(request.ttl_hours)?;
    let manifest = validate_declarative_manifest(&request.manifest_json)?;
    Ok(DraftRecord {
        id: Uuid::now_v7(),
        user_id: user.clone(),
        package_id: manifest.id.as_str().to_owned(),
        manifest_json: request.manifest_json,
        expires_at: now + Duration::hours(ttl_hours),
        created_at: now,
    })
}

#[cfg(test)]
mod test {
    use super::*;

    fn declarative_manifest() -> serde_json::Value {
        serde_json::json!({
            "manifestVersion": "0.2",
            "id": "rox.draft-demo",
            "publisher": { "id": "rox", "name": "Rox" },
            "version": "0.1.0",
            "display": {
                "nameKey": "card_name",
                "summaryKey": "card_summary",
                "descriptionKey": "card_description"
            },
            "compatibility": {
                "rox": { "min": "2026.4.28.0", "below": "2027.1.0.0" },
                "sdk": { "min": "0.2.0", "below": "0.3.0" }
            },
            "platforms": ["web"],
            "locales": { "namespace": "extDraftDemo", "supported": ["en", "ru"] },
            "execution": { "kind": "declarative" },
            "contributions": [
                {
                    "kind": "contentTransform",
                    "id": "hide-noise",
                    "titleKey": "t",
                    "target": "conversation-list",
                    "ops": [
                        {
                            "op": "hideWhere",
                            "when": { "field": "status", "values": ["archived"] }
                        }
                    ]
                }
            ],
            "permissions": [],
            "license": "MIT",
            "source": { "kind": "original" }
        })
    }

    #[test]
    fn enforces_consent_quota_and_ttl() {
        let user = UserId::new("macro|alice@example.test");
        let now = Utc::now();
        let manifest = declarative_manifest();

        assert_eq!(
            build_draft_record(
                &user,
                DraftRequest {
                    manifest_json: manifest.clone(),
                    ttl_hours: Some(12),
                    preview_consent: false,
                },
                0,
                now
            ),
            Err(DraftError::PreviewConsentRequired)
        );
        assert_eq!(
            build_draft_record(
                &user,
                DraftRequest {
                    manifest_json: manifest.clone(),
                    ttl_hours: Some(12),
                    preview_consent: true,
                },
                MAX_DRAFTS_PER_USER,
                now
            ),
            Err(DraftError::LimitReached)
        );
        assert_eq!(
            build_draft_record(
                &user,
                DraftRequest {
                    manifest_json: manifest.clone(),
                    ttl_hours: Some(25),
                    preview_consent: true,
                },
                0,
                now
            ),
            Err(DraftError::TtlExceeded)
        );
        let ok = build_draft_record(
            &user,
            DraftRequest {
                manifest_json: manifest,
                ttl_hours: Some(6),
                preview_consent: true,
            },
            4,
            now,
        )
        .expect("valid draft");
        assert_eq!(ok.package_id, "rox.draft-demo");
        assert_eq!(ok.expires_at, now + Duration::hours(6));
    }

    #[test]
    fn rejects_bundled_execution_and_code_handlers() {
        let mut bundled = declarative_manifest();
        bundled["execution"] = serde_json::json!({ "kind": "bundled", "web": true });
        assert!(matches!(
            validate_declarative_manifest(&bundled),
            Err(DraftError::NotDeclarativeOnly { .. })
        ));

        let mut with_command = declarative_manifest();
        with_command["contributions"] = serde_json::json!([
            {
                "kind": "command",
                "id": "run",
                "titleKey": "t",
                "handler": "run"
            }
        ]);
        assert!(matches!(
            validate_declarative_manifest(&with_command),
            Err(DraftError::InvalidManifest(_) | DraftError::NotDeclarativeOnly { .. })
        ));
    }
}
