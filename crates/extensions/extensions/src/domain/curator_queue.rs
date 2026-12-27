//! Curator draft queue service for external verified catalog sources (v0.2, D16).
//!
//! Security invariants:
//! - External verified indexes can ONLY propose `Draft` entries into `extension_curator_draft_queue`.
//! - Draft entries can NEVER auto-publish, NEVER become installable, and NEVER mutate
//!   `extension_releases`, `extension_packages`, or the main Marketplace index.
//! - Disabling the external catalog-sources extension (`rox.ext.catalog-sources` or any other)
//!   leaves the main Marketplace completely unaffected: core has zero per-package hardcoding and
//!   the main Marketplace never reads the curator draft queue.

use crate::domain::authority::capability::{Capability, Target};
use crate::domain::authority::decide::{Broker, Decision};
use crate::domain::authority::ids::PackageId;
use crate::domain::authority::model::Actor;
use crate::domain::models::ErrorCode;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use extension_catalog::model::{SignatureEnvelope, TrustDomain, TrustRoots};
use extension_catalog::queue::{CuratorDraftCandidate, CuratorDraftState, extract_verified_drafts};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

/// Persisted curator draft queue row. Notice there is no `publish` transition here and
/// `installable` is structurally always `false`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuratorDraftRecord {
    /// Draft id (UUIDv7).
    pub draft_id: Uuid,
    /// User who submitted the proposal.
    pub proposed_by: String,
    /// Verified candidate facts.
    #[serde(flatten)]
    pub candidate: CuratorDraftCandidate,
    /// Optional dismissal reason set by a curator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dismiss_reason: Option<String>,
}

/// Request to propose drafts from a verified external index.
/// `deny_unknown_fields` ensures callers cannot smuggle `status: "published"` or `autoPublish: true`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposeExternalDraftRequest {
    /// HTTPS URL of the external index.
    pub source_url: String,
    /// Canonical JSON bytes of the external `index.json`.
    pub index_json: String,
    /// Detached Ed25519 signature envelope of `index.json`.
    pub signature: SignatureEnvelope,
    /// Explicit trust roots pinning the external publisher's public key(s).
    pub trust_roots: TrustRoots,
    /// Optional package id filter to propose a single package from the index.
    #[serde(default)]
    pub package_id: Option<String>,
}

/// Result of proposing external drafts into the curator queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposeExternalDraftOutcome {
    /// Created draft records (every record has `state == Draft` and `installable == false`).
    pub drafts: Vec<CuratorDraftRecord>,
    /// Explicitly `false`: external intake can never publish or make releases installable.
    pub published: bool,
}

/// Storage port for `extension_curator_draft_queue`. Strictly isolated from `extension_releases`
/// and `extension_packages`.
#[async_trait]
pub trait CuratorDraftQueueStore: Send + Sync {
    /// Insert draft rows (`status = 'draft'`).
    async fn insert_drafts(
        &self,
        records: Vec<CuratorDraftRecord>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode>;

    /// List curator draft rows (optionally filtered by state).
    async fn list_drafts(
        &self,
        state: Option<CuratorDraftState>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode>;

    /// Dismiss a queued draft (`Draft -> Dismissed`). Never publishes.
    async fn dismiss_draft(
        &self,
        draft_id: Uuid,
        reason: String,
    ) -> Result<Option<CuratorDraftRecord>, ErrorCode>;
}

/// Service handling external index draft proposals into the curator queue.
pub struct CuratorQueueService {
    broker: Arc<Broker>,
    store: Arc<dyn CuratorDraftQueueStore>,
    accepted_domains: Vec<TrustDomain>,
    now: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
}

impl CuratorQueueService {
    /// Compose the curator queue service.
    #[must_use]
    pub fn new(
        broker: Arc<Broker>,
        store: Arc<dyn CuratorDraftQueueStore>,
        accepted_domains: Vec<TrustDomain>,
        now: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    ) -> Self {
        Self {
            broker,
            store,
            accepted_domains,
            now,
        }
    }

    /// Propose draft entries from an external signed index into the curator queue.
    ///
    /// Enforces `Capability::CatalogPropose` on `Target::CuratorQueue`, verifies the external
    /// index cryptographically, and writes strictly `Draft` (`installable: false`) rows.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::CatalogUntrusted`], [`ErrorCode::CatalogStale`],
    /// [`ErrorCode::InvalidInput`], or broker denial codes.
    pub async fn propose_from_external_index(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: ProposeExternalDraftRequest,
    ) -> Result<ProposeExternalDraftOutcome, ErrorCode> {
        let decision = self
            .broker
            .decide(
                actor,
                package,
                Capability::CatalogPropose,
                &Target::CuratorQueue,
            )
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        if let Decision::Deny(denial) = decision {
            return Err(map_deny(denial.code));
        }

        let now = (self.now)();
        let (_verified_index, candidates) = extract_verified_drafts(
            &request.source_url,
            request.index_json.as_bytes(),
            &request.signature,
            &request.trust_roots,
            &self.accepted_domains,
            now,
            request.package_id.as_deref(),
        )
        .map_err(map_catalog_error)?;

        if candidates.is_empty() {
            return Err(ErrorCode::ReleaseUnknown);
        }

        let records: Vec<CuratorDraftRecord> = candidates
            .into_iter()
            .map(|mut candidate| {
                // Defense-in-depth: force Draft & non-installable unconditionally.
                candidate.state = CuratorDraftState::Draft;
                candidate.installable = false;
                CuratorDraftRecord {
                    draft_id: Uuid::now_v7(),
                    proposed_by: actor.user.to_string(),
                    candidate,
                    dismiss_reason: None,
                }
            })
            .collect();

        let stored = self.store.insert_drafts(records).await?;
        Ok(ProposeExternalDraftOutcome {
            drafts: stored,
            published: false,
        })
    }

    /// List curator drafts for review.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::HostUnavailable`] on store failure.
    pub async fn list_drafts(
        &self,
        state: Option<CuratorDraftState>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
        self.store.list_drafts(state).await
    }

    /// Dismiss a draft entry.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::NotFound`] if the draft does not exist, or [`ErrorCode::InvalidInput`].
    pub async fn dismiss_draft(
        &self,
        draft_id: Uuid,
        reason: String,
    ) -> Result<CuratorDraftRecord, ErrorCode> {
        let trimmed = reason.trim();
        if trimmed.is_empty() || trimmed.len() > 500 || trimmed.chars().any(char::is_control) {
            return Err(ErrorCode::InvalidInput);
        }
        self.store
            .dismiss_draft(draft_id, trimmed.to_owned())
            .await?
            .ok_or(ErrorCode::NotFound)
    }
}

fn map_catalog_error(err: extension_catalog::CatalogError) -> ErrorCode {
    use extension_catalog::{CatalogError, TrustFailure};
    match err {
        CatalogError::TrustFailed(TrustFailure::Expired(_)) => ErrorCode::CatalogStale,
        CatalogError::TrustFailed(_) => ErrorCode::CatalogUntrusted,
        CatalogError::Usage(_) => ErrorCode::InvalidInput,
        _ => ErrorCode::SchemaInvalid,
    }
}

fn map_deny(code: crate::domain::authority::decide::DenyCode) -> ErrorCode {
    use crate::domain::authority::decide::DenyCode;
    match code {
        DenyCode::NotInstalled => ErrorCode::NotInstalled,
        DenyCode::Deactivated => ErrorCode::Deactivated,
        DenyCode::CapabilityUnavailable => ErrorCode::CapabilityUnavailable,
        DenyCode::PolicyDenied => ErrorCode::PolicyDenied,
        DenyCode::PermissionDenied => ErrorCode::PermissionDenied,
        DenyCode::PermissionRevoked => ErrorCode::PermissionRevoked,
        DenyCode::Forbidden => ErrorCode::Forbidden,
    }
}

/// Thread-safe in-memory [`CuratorDraftQueueStore`] for host wiring and tests.
/// Strictly isolated from `extension_releases` and the main Marketplace catalog.
#[derive(Debug, Default)]
pub struct InMemoryCuratorDraftQueueStore {
    rows: std::sync::Mutex<Vec<CuratorDraftRecord>>,
}

#[async_trait]
impl CuratorDraftQueueStore for InMemoryCuratorDraftQueueStore {
    async fn insert_drafts(
        &self,
        records: Vec<CuratorDraftRecord>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
        let mut guard = self.rows.lock().map_err(|_| ErrorCode::HostUnavailable)?;
        guard.extend(records.clone());
        Ok(records)
    }

    async fn list_drafts(
        &self,
        state: Option<CuratorDraftState>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
        let guard = self.rows.lock().map_err(|_| ErrorCode::HostUnavailable)?;
        Ok(guard
            .iter()
            .filter(|row| state.is_none() || state == Some(row.candidate.state))
            .cloned()
            .collect())
    }

    async fn dismiss_draft(
        &self,
        draft_id: Uuid,
        reason: String,
    ) -> Result<Option<CuratorDraftRecord>, ErrorCode> {
        let mut guard = self.rows.lock().map_err(|_| ErrorCode::HostUnavailable)?;
        let Some(row) = guard.iter_mut().find(|r| r.draft_id == draft_id) else {
            return Ok(None);
        };
        row.candidate.state = CuratorDraftState::Dismissed;
        row.dismiss_reason = Some(reason);
        Ok(Some(row.clone()))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Scope;
    use crate::domain::authority::testing::*;
    use chrono::TimeDelta;
    use extension_catalog::canonical::to_canonical_json;
    use extension_catalog::digest::{ContentHash, Sha256Hex, permissions_sha256};
    use extension_catalog::model::{
        Card, CardText, Compatibility, Decision as CatalogDecision, ExecutionKind, Index,
        PackageEntry, Platform, Publisher, ReleaseEntry, ReleaseState, SCHEMA_VERSION,
        SignatureContext, Source, SourceKind, VersionRange,
    };
    use extension_catalog::signature::CatalogSigningKey;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    struct InMemoryDraftStore(Mutex<Vec<CuratorDraftRecord>>);

    #[async_trait]
    impl CuratorDraftQueueStore for InMemoryDraftStore {
        async fn insert_drafts(
            &self,
            records: Vec<CuratorDraftRecord>,
        ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
            let mut guard = self.0.lock().unwrap();
            guard.extend(records.clone());
            Ok(records)
        }

        async fn list_drafts(
            &self,
            state: Option<CuratorDraftState>,
        ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
            let guard = self.0.lock().unwrap();
            Ok(guard
                .iter()
                .filter(|r| state.is_none_or(|s| r.candidate.state == s))
                .cloned()
                .collect())
        }

        async fn dismiss_draft(
            &self,
            draft_id: Uuid,
            reason: String,
        ) -> Result<Option<CuratorDraftRecord>, ErrorCode> {
            let mut guard = self.0.lock().unwrap();
            for rec in guard.iter_mut() {
                if rec.draft_id == draft_id {
                    rec.candidate.state = CuratorDraftState::Dismissed;
                    rec.dismiss_reason = Some(reason);
                    return Ok(Some(rec.clone()));
                }
            }
            Ok(None)
        }
    }

    fn signed_external_index(
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> (String, SignatureEnvelope, TrustRoots) {
        let signing_key = CatalogSigningKey::generate_test();
        let index = Index {
            schema_version: SCHEMA_VERSION,
            catalog_id: "community-ext".to_owned(),
            trust_domain: TrustDomain::Test,
            sequence: 1,
            generated_at: now - TimeDelta::minutes(5),
            expires_at,
            previous_sha256: None,
            packages: vec![PackageEntry {
                id: "acme.widget".to_owned(),
                publisher: Publisher {
                    id: "acme".to_owned(),
                    name: "Acme".to_owned(),
                },
                source: Source {
                    kind: SourceKind::Original,
                    upstream: None,
                },
                license: "MIT".to_owned(),
                card: Card {
                    locales: BTreeMap::from([
                        (
                            "en".to_owned(),
                            CardText {
                                name: "Widget".to_owned(),
                                summary: "A sample community widget".to_owned(),
                            },
                        ),
                        (
                            "ru".to_owned(),
                            CardText {
                                name: "Виджет".to_owned(),
                                summary: "Пример виджета сообщества".to_owned(),
                            },
                        ),
                    ]),
                    icon: None,
                    categories: vec!["productivity".to_owned()],
                },
                releases: vec![ReleaseEntry {
                    version: "1.0.0".to_owned(),
                    state: ReleaseState::Published,
                    published_at: now - TimeDelta::minutes(10),
                    content_hash: ContentHash::try_from(
                        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                            .to_owned(),
                    )
                    .unwrap(),
                    compatibility: Compatibility {
                        rox: VersionRange {
                            min: "2026.4.28.0".to_owned(),
                            below: "2027.1.0.0".to_owned(),
                        },
                        sdk: VersionRange {
                            min: "0.2.0".to_owned(),
                            below: "0.3.0".to_owned(),
                        },
                        manifest_format: None,
                        requires: Vec::new(),
                    },
                    platforms: vec![Platform::Web],
                    execution: ExecutionKind::Bundled,
                    permissions: vec!["tasks.read".to_owned()],
                    permissions_sha256: permissions_sha256(&["tasks.read".to_owned()]),
                    dependencies: vec![],
                    decision: CatalogDecision {
                        curator: "community-curator".to_owned(),
                        decided_at: now - TimeDelta::minutes(10),
                        evidence_sha256: Sha256Hex::digest(b"evidence"),
                    },
                    revocation: None,
                }],
            }],
        };
        let bytes = to_canonical_json(&index).unwrap();
        let envelope = signing_key.sign(SignatureContext::Index, "community-ext", 1, &bytes);
        let trust_roots = TrustRoots {
            schema_version: SCHEMA_VERSION,
            keys: vec![signing_key.trust_root("community-ext", now - TimeDelta::days(1))],
        };
        (String::from_utf8(bytes).unwrap(), envelope, trust_roots)
    }

    #[tokio::test]
    async fn d16_verified_external_index_creates_draft_only_never_publishes_or_installs() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::CatalogPropose);
            state.grants.push(standing_grant(
                Capability::CatalogPropose,
                Scope::CuratorQueue,
            ));
        });
        let store = Arc::new(InMemoryDraftStore(Mutex::new(Vec::new())));
        let now = start();
        let svc = CuratorQueueService::new(
            Arc::new(broker(&world, &clock)),
            store.clone(),
            vec![TrustDomain::Test],
            Arc::new(move || now),
        );

        let (index_json, signature, trust_roots) =
            signed_external_index(now, now + TimeDelta::days(7));

        let outcome = svc
            .propose_from_external_index(
                &ann_person(),
                &package(),
                ProposeExternalDraftRequest {
                    source_url: "https://community.example.com/index.json".to_owned(),
                    index_json: index_json.clone(),
                    signature: signature.clone(),
                    trust_roots: trust_roots.clone(),
                    package_id: None,
                },
            )
            .await
            .expect("verified external index queues draft");

        assert!(!outcome.published);
        assert_eq!(outcome.drafts.len(), 1);
        assert_eq!(outcome.drafts[0].candidate.state, CuratorDraftState::Draft);
        assert!(!outcome.drafts[0].candidate.installable);
        assert_eq!(outcome.drafts[0].candidate.package_id, "acme.widget");

        // Attempting to inject autoPublish/status fields is rejected at deserialization.
        let injected = serde_json::json!({
            "sourceUrl": "https://community.example.com/index.json",
            "indexJson": index_json,
            "signature": signature,
            "trustRoots": trust_roots,
            "autoPublish": true,
            "status": "published"
        });
        assert!(serde_json::from_value::<ProposeExternalDraftRequest>(injected).is_err());

        // Main Marketplace (`world.installs` / main catalog) was never mutated, and disabling
        // the catalog-sources package blocks further proposals without touching Marketplace.
        world.with(|state| state.installs[0].enabled = false);
        let after_disable = svc
            .propose_from_external_index(
                &ann_person(),
                &package(),
                ProposeExternalDraftRequest {
                    source_url: "https://community.example.com/index.json".to_owned(),
                    index_json,
                    signature,
                    trust_roots,
                    package_id: None,
                },
            )
            .await;
        assert_eq!(after_disable, Err(ErrorCode::Deactivated));
        // Previously queued drafts remain isolated in the curator queue only.
        assert_eq!(
            svc.list_drafts(Some(CuratorDraftState::Draft))
                .await
                .unwrap()
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn d16_tampered_or_expired_external_index_is_rejected() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::CatalogPropose);
            state.grants.push(standing_grant(
                Capability::CatalogPropose,
                Scope::CuratorQueue,
            ));
        });
        let store = Arc::new(InMemoryDraftStore(Mutex::new(Vec::new())));
        let now = start();
        let svc = CuratorQueueService::new(
            Arc::new(broker(&world, &clock)),
            store.clone(),
            vec![TrustDomain::Test],
            Arc::new(move || now),
        );

        // 1. Tampered index bytes -> CatalogUntrusted.
        let (index_json, signature, trust_roots) =
            signed_external_index(now, now + TimeDelta::days(7));
        let tampered = index_json.replace("Widget", "Hacked");
        let err = svc
            .propose_from_external_index(
                &ann_person(),
                &package(),
                ProposeExternalDraftRequest {
                    source_url: "https://community.example.com/index.json".to_owned(),
                    index_json: tampered,
                    signature,
                    trust_roots,
                    package_id: None,
                },
            )
            .await;
        assert_eq!(err, Err(ErrorCode::CatalogUntrusted));

        // 2. Expired index -> CatalogStale.
        let (exp_json, exp_sig, exp_roots) =
            signed_external_index(now, now - TimeDelta::seconds(1));
        let err_exp = svc
            .propose_from_external_index(
                &ann_person(),
                &package(),
                ProposeExternalDraftRequest {
                    source_url: "https://community.example.com/index.json".to_owned(),
                    index_json: exp_json,
                    signature: exp_sig,
                    trust_roots: exp_roots,
                    package_id: None,
                },
            )
            .await;
        assert_eq!(err_exp, Err(ErrorCode::CatalogStale));
        assert!(svc.list_drafts(None).await.unwrap().is_empty());
    }
}
