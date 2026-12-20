//! Rows the broker reads and writes, the caller, errors and the audit entry.

use super::capability::{Capability, Scope, Validity};
use super::ids::{
    ConsentId, DecisionId, GrantId, InstallId, LeaseId, OperationId, PackageId, PlanDigest,
    ProfileId, TeamId,
};
use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The authenticated caller. Built by the inbound adapter from `RoxAuthorization` only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    /// The user whose rights the call uses. An agent teammate is a user.
    pub user: RoxUserIdStr<'static>,
    /// Person in a signed-in session, or a program.
    pub kind: ActorKind,
    /// Agent session the call runs in, from the host credential. Serves `session` grants.
    pub session: Option<uuid::Uuid>,
    /// Operation the call belongs to, minted by the host (the agent tool adapter derives it from the tool call id).
    /// Serves `once` grants.
    pub operation: Option<OperationId>,
}

/// Who stands behind the credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    /// `CredentialAttribution::Person` with `CredentialOrigin::Session`. The only kind that may consent.
    PersonInSession,
    /// An agent run, a bot, a runtime, an API key, or a person outside a signed-in session.
    Program,
    /// A scheduled `backgroundTask` run (contract 8.1, C1): acts with the personal profile owner's rights, and is
    /// refused `model.call` on a team profile. Never consents.
    BackgroundTask,
}

/// The install that runs for a user and a package, as the lifecycle module resolves it (team install wins).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallView {
    /// Install id.
    pub id: InstallId,
    /// Profile that holds it.
    pub profile: ProfileId,
    /// Package id.
    pub package: PackageId,
    /// Active version.
    pub version: String,
    /// Owner user of a personal profile (`extension_profiles.user_id`); `None` for a team profile.
    pub owner_user: Option<RoxUserIdStr<'static>>,
    /// Team that owns the profile; `None` for a personal profile.
    pub team: Option<TeamId>,
    /// Whether the install is enabled.
    pub enabled: bool,
    /// Whether the install is a tombstone.
    pub removed: bool,
    /// Authority epoch. A revocation adds 1.
    pub authority_epoch: i64,
    /// End of the temporary enable that governs the current generation, if any.
    pub expires_at: Option<DateTime<Utc>>,
}

impl InstallView {
    /// Whether the install runs at `now`: live, enabled, and its temporary enable (if any) not yet over.
    /// A due row reads as off before the expiry job turns it back.
    #[must_use]
    pub fn runs_at(&self, now: DateTime<Utc>) -> bool {
        !self.removed && self.enabled && self.expires_at.is_none_or(|at| at > now)
    }
}

/// Who a grant serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    /// The user who granted it.
    #[serde(rename = "self")]
    OnlyGranter,
    /// Every member of the team that owns the profile.
    Team,
}

/// One grant row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// Grant id.
    pub id: GrantId,
    /// Install it belongs to.
    pub install: InstallId,
    /// User it serves (for `Team`, the granter).
    pub user: RoxUserIdStr<'static>,
    /// Audience.
    pub audience: Audience,
    /// Capability.
    pub capability: Capability,
    /// Upper bound of targets.
    pub scope: Scope,
    /// Validity.
    pub validity: Validity,
    /// Consent that created it.
    pub consent: ConsentId,
    /// Set when a `once` grant was used.
    pub consumed_at: Option<DateTime<Utc>>,
    /// Set by revocation. Kept as a revocation mark.
    pub revoked_at: Option<DateTime<Utc>>,
}

impl Grant {
    /// Whether the grant can serve a call at `now`. A revoked, consumed or ended grant cannot.
    #[must_use]
    pub fn is_live(&self, now: DateTime<Utc>) -> bool {
        if self.revoked_at.is_some() || self.consumed_at.is_some() {
            return false;
        }
        match self.validity {
            Validity::Until { at } => now < at,
            Validity::Once { .. } | Validity::Session { .. } | Validity::Standing => true,
        }
    }
}

/// One requested grant inside a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantRequest {
    /// Capability.
    pub capability: Capability,
    /// Scope.
    pub scope: Scope,
    /// Validity.
    pub validity: Validity,
    /// Audience.
    pub audience: Audience,
}

/// One grant of a plan with its package: the unit a consent binds and a redemption compares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedGrant {
    /// Package the grant is for.
    pub package_id: PackageId,
    /// The grant.
    pub grant: GrantRequest,
}

/// One entry of `Plan.effect.permission_diff`, as the broker writes it for each change. The digest covers it,
/// so the grant set of a plan is fixed by its digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionDiff {
    /// Package of the change.
    pub package_id: PackageId,
    /// Grants the change adds. Empty when it widens nothing.
    pub added: Vec<GrantRequest>,
}

/// The grant set a stored plan carries: every `added` entry of its permission diff, in plan order.
///
/// # Errors
///
/// [`AuthorityError::HostUnavailable`] when an entry is not a [`PermissionDiff`]: a plan this code did not write
/// grants nothing.
pub fn planned_grants(
    plan: &crate::domain::models::Plan,
) -> Result<Vec<PlannedGrant>, AuthorityError> {
    let mut grants = Vec::new();
    for value in &plan.effect.permission_diff {
        let diff: PermissionDiff =
            serde_json::from_value(value.clone()).map_err(|_| AuthorityError::HostUnavailable)?;
        grants.extend(diff.added.into_iter().map(|grant| PlannedGrant {
            package_id: diff.package_id.clone(),
            grant,
        }));
    }
    Ok(grants)
}

/// A grant set in a canonical form for equality: one JSON text per grant, sorted, duplicates removed.
#[must_use]
pub fn canonical_grant_set(grants: &[PlannedGrant]) -> Vec<String> {
    let mut texts: Vec<String> = grants
        .iter()
        .map(|grant| serde_json::to_string(grant).unwrap_or_default())
        .collect();
    texts.sort();
    texts.dedup();
    texts
}

/// The part of a stored plan the consent route needs. The lifecycle module owns the plan row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanForConsent {
    /// Plan and operation id.
    pub operation: OperationId,
    /// Digest of the canonical plan text.
    pub digest: PlanDigest,
    /// Profile the plan changes.
    pub profile: ProfileId,
    /// Team that owns the profile, if any.
    pub team: Option<TeamId>,
    /// Package the grants are for.
    pub package: PackageId,
    /// Grants the plan would write.
    pub grants: Vec<GrantRequest>,
    /// Plan expiry.
    pub expires_at: DateTime<Utc>,
}

/// `extension_team_policies` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamPolicy {
    /// `allow` or `deny`.
    pub effect: PolicyEffect,
    /// Capabilities a member may grant and use. `None` means no ceiling.
    pub permission_ceiling: Option<BTreeSet<Capability>>,
}

/// Team policy effect. A missing row allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyEffect {
    /// Allow.
    Allow,
    /// Deny install, enable and every call.
    Deny,
}

impl TeamPolicy {
    /// Merge the rows of several teams for one package. Deny wins. Ceilings intersect. No rows gives `None`.
    #[must_use]
    pub fn merge(rows: impl IntoIterator<Item = TeamPolicy>) -> Option<TeamPolicy> {
        let mut merged: Option<TeamPolicy> = None;
        for row in rows {
            merged = Some(match merged {
                None => row,
                Some(previous) => {
                    let effect = if previous.effect == PolicyEffect::Deny
                        || row.effect == PolicyEffect::Deny
                    {
                        PolicyEffect::Deny
                    } else {
                        PolicyEffect::Allow
                    };
                    let permission_ceiling =
                        match (previous.permission_ceiling, row.permission_ceiling) {
                            (Some(left), Some(right)) => {
                                Some(left.intersection(&right).copied().collect())
                            }
                            (Some(only), None) | (None, Some(only)) => Some(only),
                            (None, None) => None,
                        };
                    TeamPolicy {
                        effect,
                        permission_ceiling,
                    }
                }
            });
        }
        merged
    }

    /// Whether the policy admits one capability of the package.
    #[must_use]
    pub fn admits(&self, capability: Capability) -> bool {
        if self.effect == PolicyEffect::Deny {
            return false;
        }
        self.permission_ceiling
            .as_ref()
            .is_none_or(|ceiling| ceiling.contains(&capability))
    }
}

/// Grants and policy read for one decision, under one install epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantSnapshot {
    /// Grants of the install that serve the user, live or not. Revoked rows let the broker say `permission_revoked`.
    pub grants: Vec<Grant>,
    /// Team policy row for the package, if any.
    pub policy: Option<TeamPolicy>,
}

/// Result of one committed revocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokeCommit {
    /// Grants that the transaction revoked. Empty on an idempotent repeat.
    pub revoked: Vec<GrantId>,
    /// Install epoch after the transaction.
    pub authority_epoch: i64,
    /// Leases the transaction moved to `stopping`.
    pub stopping: Vec<LeaseId>,
    /// Commit time, for `revocation.stop_ms`.
    pub committed_at: DateTime<Utc>,
    /// Whether this call repeated an earlier operation with the same body.
    pub repeated: bool,
}

/// Closed error list. The code is the same at HTTP, SDK, agent tool, audit `result_code` and i18n `error_<code>`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthorityError {
    /// Storage or a port failed. Nothing is allowed.
    #[error("host_unavailable")]
    HostUnavailable,
    /// A foreign or missing profile, plan or install.
    #[error("not_found")]
    NotFound,
    /// The caller may not do this.
    #[error("forbidden")]
    Forbidden,
    /// A program called a consent route.
    #[error("program_cannot_consent")]
    ProgramCannotConsent,
    /// The plan digest changed.
    #[error("plan_stale")]
    PlanStale,
    /// The plan expired.
    #[error("plan_expired")]
    PlanExpired,
    /// No unused, unexpired consent for this digest.
    #[error("consent_missing")]
    ConsentMissing,
    /// Team policy refuses.
    #[error("policy_denied")]
    PolicyDenied,
    /// A request violates a vocabulary rule.
    #[error("invalid_input")]
    InvalidInput,
    /// The same operation id came with another body.
    #[error("idempotency_key_reused")]
    IdempotencyKeyReused,
    /// The package is not installed in the profile.
    #[error("not_installed")]
    NotInstalled,
    /// Another live lease holds the resource.
    #[error("resource_busy")]
    ResourceBusy {
        /// Whether the holder is the same user. The holder's lease id is never disclosed.
        owner_is_you: bool,
    },
    /// A limit is reached.
    #[error("quota_exceeded")]
    QuotaExceeded,
    /// The lease id is not the live row, or the row is not in the state the command needs.
    #[error("lease_stale")]
    LeaseStale,
    /// The decision proof is for another install, target or epoch, or it expired.
    #[error("permission_denied")]
    PermissionDenied,
    /// An in-flight host-mediated call was cancelled (for example by revocation or disable).
    #[error("cancelled")]
    Cancelled,
}

impl AuthorityError {
    /// Contract error code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::HostUnavailable => "host_unavailable",
            Self::NotFound => "not_found",
            Self::Forbidden => "forbidden",
            Self::ProgramCannotConsent => "program_cannot_consent",
            Self::PlanStale => "plan_stale",
            Self::PlanExpired => "plan_expired",
            Self::ConsentMissing => "consent_missing",
            Self::PolicyDenied => "policy_denied",
            Self::InvalidInput => "invalid_input",
            Self::IdempotencyKeyReused => "idempotency_key_reused",
            Self::NotInstalled => "not_installed",
            Self::ResourceBusy { .. } => "resource_busy",
            Self::QuotaExceeded => "quota_exceeded",
            Self::LeaseStale => "lease_stale",
            Self::PermissionDenied => "permission_denied",
            Self::Cancelled => "cancelled",
        }
    }
}

/// `extension_audit.action` values written by this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    /// A call decision.
    Call,
    /// A consent row.
    Consent,
    /// Grants written from a consent.
    Grant,
    /// Grants revoked.
    Revoke,
    /// Effects of a revocation finished; `detail.stop_ms` holds the time from commit.
    RevocationApplied,
    /// Lease intent row created.
    LeaseCreate,
    /// Lease set `active` after verification.
    LeaseConfirm,
    /// Lease reached `released` or `expired`.
    LeaseRelease,
    /// A cleanup could not reach the executor.
    Cleanup,
}

impl AuditAction {
    /// Stored value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Consent => "consent",
            Self::Grant => "grant",
            Self::Revoke => "revoke",
            Self::RevocationApplied => "revocation_applied",
            Self::LeaseCreate => "lease_create",
            Self::LeaseConfirm => "lease_confirm",
            Self::LeaseRelease => "lease_release",
            Self::Cleanup => "cleanup",
        }
    }
}

/// One audit row. `detail` holds allow-listed keys only: no secret, text, token, argument, result or setting value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// Event time.
    pub occurred_at: DateTime<Utc>,
    /// Action.
    pub action: AuditAction,
    /// Caller user, when one exists.
    pub actor: Option<RoxUserIdStr<'static>>,
    /// Install.
    pub install: Option<InstallId>,
    /// Profile.
    pub profile: Option<ProfileId>,
    /// Package.
    pub package: Option<PackageId>,
    /// Capability, for call and grant rows.
    pub capability: Option<Capability>,
    /// Lease, for lease rows.
    pub lease: Option<LeaseId>,
    /// Operation, for management rows.
    pub operation: Option<OperationId>,
    /// Decision, for call rows.
    pub decision_id: Option<DecisionId>,
    /// `allow` or `deny`, for decisions.
    pub decision: Option<&'static str>,
    /// Contract error code of a refusal.
    pub result_code: Option<&'static str>,
    /// Allow-listed numbers, for example `stop_ms`.
    pub detail: Vec<(&'static str, i64)>,
}

impl AuditEntry {
    /// An entry with only time and action set.
    #[must_use]
    pub fn new(occurred_at: DateTime<Utc>, action: AuditAction) -> Self {
        Self {
            occurred_at,
            action,
            actor: None,
            install: None,
            profile: None,
            package: None,
            capability: None,
            lease: None,
            operation: None,
            decision_id: None,
            decision: None,
            result_code: None,
            detail: Vec::new(),
        }
    }
}
