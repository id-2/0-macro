//! Ports the management router depends on.
//!
//! `ExtensionLifecycle` is implemented by the lifecycle module (role P3) and `ExtensionAuthority`
//! by the authority module (role P4). Both speak the wire types of [`super::model`] so the HTTP
//! layer has no dependency on storage or domain internals. Adapters map their domain types into
//! these and map every failure to one [`ErrorCode`].
use super::model::*;
use crate::domain::bot_template::TemplateBot;
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The authenticated person behind a management call. Identity comes from the host credential,
/// never from the request body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// Rox user id; an email, so it is never recorded on spans.
    pub user_id: RoxUserIdStr<'static>,
}

/// Who owns a profile. Exactly one of user or team (contract 6.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileOwner {
    /// Personal profile: only this user reads or changes it.
    User(RoxUserIdStr<'static>),
    /// Team profile: members read it, `Admin` and `Owner` change it.
    Team(Uuid),
}

/// A caller's role in a team. Mirrors `teams::domain::model::TeamRole`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamRole {
    /// Reads the team profile.
    Member,
    /// Reads and changes the team profile.
    Admin,
    /// Reads and changes the team profile.
    Owner,
}

/// Closed management error vocabulary; a subset of contract 6.6 with identical snake-case names.
/// Manifest and set codes that only block a plan travel inside `Plan.effect.blockedBy` instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionErrorCode)]
pub enum ErrorCode {
    /// Absent, or concealed by the caller's access boundary. Forbidden answers use this code too.
    NotFound,
    /// Kept for ports; the router answers it as `not_found`.
    Forbidden,
    /// A team policy refuses the change.
    PolicyDenied,
    /// A program credential tried to consent.
    ProgramCannotConsent,
    /// The plan widens permissions and no unused consent row matches its digest.
    ConsentMissing,
    /// The catalog index is older than the service accepts.
    CatalogStale,
    /// The catalog index signature did not verify.
    CatalogUntrusted,
    /// No catalog entry for the package id.
    UnknownPackage,
    /// The requested release is not in the index.
    ReleaseUnknown,
    /// The release is on the revocation list.
    ReleaseRevoked,
    /// The release is not contained in the running build.
    ReleaseNotBundled,
    /// Release content does not match its signed hash.
    IntegrityFailed,
    /// The sent digest differs, or the profile revision or catalog sequence moved since planning.
    PlanStale,
    /// The plan is older than its expiry.
    PlanExpired,
    /// The same operation id arrived with another body.
    IdempotencyKeyReused,
    /// Another operation on the same profile and package is not terminal.
    OperationInProgress,
    /// Cancel arrived after the snapshot phase.
    TooLate,
    /// Other installs depend on the package.
    HasDependents,
    /// The package is not installed in the profile.
    NotInstalled,
    /// Rollback has no previous release to pin.
    NoPreviousVersion,
    /// A declared dependency is absent.
    DependencyMissing,
    /// A dependency is installed at a version outside the declared range.
    DependencyVersionOutOfRange,
    /// Dependencies form a cycle.
    DependencyCycle,
    /// The package declares a conflict with an installed one.
    ConflictDeclared,
    /// A requested capability is not in the vocabulary.
    CapabilityUnknown,
    /// A requested capability is reserved or unavailable on this host.
    CapabilityUnavailable,
    /// Compatibility range refuses the host SDK as too old.
    SdkTooOld,
    /// Compatibility range refuses the host SDK as too new.
    SdkTooNew,
    /// Compatibility range refuses the Rox version as too old.
    RoxTooOld,
    /// Compatibility range refuses the Rox version as too new.
    RoxTooNew,
    /// The package does not support this platform.
    PlatformUnsupported,
    /// The person has as many bots as they may.
    BotLimitReached,
    /// Request syntax or a violated input invariant.
    InvalidInput,
    /// The operation or host-mediated call was cancelled.
    Cancelled,
    /// A required platform dependency is unavailable.
    HostUnavailable,
}

/// Failure returned by a port: one code, no message text, no request values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("extension management failed: {code:?}")]
pub struct PortError {
    /// Closed failure code.
    pub code: ErrorCode,
}
impl From<ErrorCode> for PortError {
    fn from(code: ErrorCode) -> Self {
        Self { code }
    }
}

/// The HTTP enum is the OpenAPI projection of [`crate::domain::models::ErrorCode`], the one closed
/// list. Codes outside the management subset (runtime and manifest codes) answer
/// `host_unavailable`; a plan carries manifest codes in `effect.blockedBy` instead.
impl From<crate::domain::models::ErrorCode> for ErrorCode {
    fn from(code: crate::domain::models::ErrorCode) -> Self {
        serde_json::from_value(serde_json::Value::String(code.as_str().to_owned()))
            .unwrap_or(Self::HostUnavailable)
    }
}

impl From<crate::domain::models::ErrorCode> for PortError {
    fn from(code: crate::domain::models::ErrorCode) -> Self {
        Self { code: code.into() }
    }
}

/// Lifecycle service (role P3): catalog reads, profiles, plan, consent, apply and health.
///
/// The router has already checked the caller's right on `profile` before any profile-scoped
/// call. Implementations still match every install, plan and operation lookup against `profile`
/// (contract 7, rule 3) and answer `not_found` for a plan of another profile.
#[async_trait::async_trait]
pub trait ExtensionLifecycle: Send + Sync {
    /// Catalog search. Writes no profile row.
    async fn catalog(&self, caller: &Caller, query: CatalogQuery)
    -> Result<CatalogPage, PortError>;
    /// One package card. `profile`, when given, is already access-checked and fills `installed`
    /// and `granted`. Unknown id: `unknown_package`.
    async fn package(
        &self,
        caller: &Caller,
        package: &str,
        profile: Option<Uuid>,
    ) -> Result<PackageDetail, PortError>;
    /// Profiles visible to the caller: personal profiles (default one created on first read)
    /// and the profiles of the caller's teams.
    async fn profiles(&self, caller: &Caller) -> Result<Vec<ProfileView>, PortError>;
    /// Server-resolved effective set of enabled, policy-admitted packages for the caller.
    async fn effective(&self, caller: &Caller) -> Result<EffectiveSet, PortError>;
    /// Web code of the test bundle at `version`. Only for a caller whose effective set holds that
    /// release; anything else is `unknown_package`.
    async fn test_bundle(
        &self,
        caller: &Caller,
        package: &str,
        version: &str,
    ) -> Result<TestBundleView, PortError>;
    /// Owner of a live profile, or `None` when it does not exist or was deleted.
    async fn profile_owner(&self, profile: Uuid) -> Result<Option<ProfileOwner>, PortError>;
    /// Store a plan with its digest, profile revision and catalog sequence. Changes no profile row.
    async fn plan(
        &self,
        caller: &Caller,
        profile: Uuid,
        changes: Vec<Change>,
    ) -> Result<Plan, PortError>;
    /// Write one consent row bound to the plan digest. Person-only: the router never calls this
    /// for a program credential.
    async fn consent(
        &self,
        caller: &Caller,
        profile: Uuid,
        plan: Uuid,
        digest: &str,
    ) -> Result<ConsentReceipt, PortError>;
    /// Apply a stored plan. The plan must hold exactly one change of `kind` for `package` in
    /// `profile`, else `invalid_input`. A changed digest gives `plan_stale`; a widening plan
    /// without a matching consent row gives `consent_missing`. Idempotent on `plan`.
    async fn apply(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: &str,
        kind: ChangeKind,
        confirm: ApplyRequest,
    ) -> Result<ApplyOutcome, PortError>;
    /// Server health records of the profile's installs (contract 14), optionally one package.
    async fn diagnostics(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: Option<String>,
    ) -> Result<Vec<InstallHealth>, PortError>;
    /// The caller's safe mode record.
    async fn safe_mode(&self, caller: &Caller) -> Result<SafeModeState, PortError>;
    /// Enter safe mode as a person. Idempotent; a repeat merges suspects and keeps the first reason.
    async fn enter_safe_mode(
        &self,
        caller: &Caller,
        request: SafeModeEnter,
    ) -> Result<SafeModeState, PortError>;
    /// Leave safe mode. The router calls it only for a person's session, after the consent dialog.
    async fn exit_safe_mode(&self, caller: &Caller) -> Result<SafeModeState, PortError>;
    /// List exclusive slot holders and human overrides for `profile` (U14).
    async fn slot_holders(
        &self,
        _caller: &Caller,
        _profile: Uuid,
    ) -> Result<Vec<SlotHolderEntry>, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Save one human exclusive-slot override for `profile` (U14).
    async fn set_slot_holder(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _request: SetSlotHolderRequest,
    ) -> Result<SlotHolderEntry, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Record a contribution health or timing report for `profile` (U17).
    async fn record_health_report(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _report: HealthReportInput,
    ) -> Result<(), PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// List curated extension packs available in this catalog (U19).
    async fn packs(&self, _caller: &Caller) -> Result<Vec<PackView>, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Build an atomic install and reverse rollback plan for a pack (U19).
    async fn plan_pack(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _request: PackPlanRequest,
    ) -> Result<PackPlanView, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Read the active theme selected for `profile` (U20).
    async fn active_theme(
        &self,
        _caller: &Caller,
        _profile: Uuid,
    ) -> Result<Option<ActiveThemeView>, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Validate (WCAG `>= 4.5:1`) and persist or clear the active theme for `profile` (U20).
    async fn set_active_theme(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _request: SetActiveThemeRequest,
    ) -> Result<Option<ActiveThemeView>, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// List per-contribution disable flags for one installed package (U26).
    async fn contribution_toggles(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _package: &str,
    ) -> Result<Vec<ContributionToggleView>, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// Persist the disable toggle for one contribution of an installed package (U26).
    async fn set_contribution_toggle(
        &self,
        _caller: &Caller,
        _profile: Uuid,
        _package: &str,
        _contribution: &str,
        _disabled: bool,
    ) -> Result<ContributionToggleView, PortError> {
        Err(ErrorCode::HostUnavailable.into())
    }
    /// The caller's bots made from templates, with what newer releases offer them.
    async fn template_bots(&self, caller: &Caller) -> Result<Vec<TemplateBot>, PortError>;
    /// Give one of them the chosen parts of a newer release. Idempotent on the release.
    async fn update_template_bot(
        &self,
        caller: &Caller,
        bot: Uuid,
        request: BotUpdateRequest,
    ) -> Result<(), PortError>;
}

/// Authority service (role P4): team roles, grants, revocation and the audit journal.
#[async_trait::async_trait]
pub trait ExtensionAuthority: Send + Sync {
    /// The caller's current role in `team`, or `None` when not a member.
    async fn team_role(&self, caller: &Caller, team: Uuid) -> Result<Option<TeamRole>, PortError>;
    /// Live grants of every install in the profile, with their capability, scope and expiry.
    async fn permissions(&self, profile: Uuid) -> Result<Vec<PermissionView>, PortError>;
    /// Revoke capabilities of one install in one transaction: `revoked_at` on grants, authority
    /// epoch plus 1, dependent parts deactivated, leases moved to `stopping`. Needs no consent.
    async fn revoke(
        &self,
        caller: &Caller,
        profile: Uuid,
        package: &str,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, PortError>;
    /// One page of `extension_audit` rows of the profile, newest first. Codes only.
    async fn audit(&self, profile: Uuid, query: AuditQuery) -> Result<AuditPage, PortError>;
}
