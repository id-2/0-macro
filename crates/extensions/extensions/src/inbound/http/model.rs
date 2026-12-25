//! Wire types of the management API. Field names are camelCase on the wire; enums are snake_case.
//! Every schema carries an `Extension` prefix so the generated web client has no name clashes.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::ports::ErrorCode;
use crate::domain::bot_template::{BotInstall, BotPart, BotPreview};

/// Most changes one plan may carry.
pub const MAX_PLAN_CHANGES: usize = 16;
/// Most capabilities one revoke request may name.
pub const MAX_REVOKE_CAPABILITIES: usize = 64;
/// Default and largest audit page size.
pub const AUDIT_PAGE_DEFAULT: u32 = 50;
/// Largest audit page size.
pub const AUDIT_PAGE_MAX: u32 = 200;

/// Sanitized failure body. Never contains request values, ids or message text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = ExtensionFailure)]
pub struct Failure {
    /// Machine-readable code; the web client maps it to `error_<code>`.
    pub code: ErrorCode,
}

/// Catalog search filters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct CatalogQuery {
    /// Free text over name, summary and keywords.
    pub query: Option<String>,
    /// Category id from the manifest vocabulary.
    pub category: Option<String>,
    /// Profile whose install state fills `installed`; access-checked like any profile read.
    pub profile_id: Option<Uuid>,
}

/// Optional profile context of a package card.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct PackageQuery {
    /// Profile whose install and grants fill `installed` and `granted`.
    pub profile_id: Option<Uuid>,
}

/// Compatibility verdict of one release for the running Rox build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionCompatibilityVerdict)]
pub struct CompatibilityVerdict {
    /// Whether this build can run the release.
    pub ok: bool,
    /// Refusal code when incompatible, such as `sdk_too_old` or `platform_unsupported`.
    pub code: Option<String>,
}

/// Team policy verdict for one package in the caller's context.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPolicyVerdict)]
pub struct PolicyVerdict {
    /// Whether team policy allows the package.
    pub allowed: bool,
    /// Refusal code when disallowed, such as `policy_denied`.
    pub code: Option<String>,
}

/// Metadata of one bundled release of a package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionReleaseSummary)]
pub struct ReleaseSummary {
    /// Release version.
    pub version: String,
    /// When the signed index published this release.
    pub published_at: Option<DateTime<Utc>>,
    /// Content hash from the signed release metadata.
    pub content_hash: String,
    /// Whether the signed index revoked this release.
    pub revoked: bool,
    /// Revocation reason code or message key when `revoked` is true.
    pub revocation_reason: Option<String>,
}

/// Update available for an installed package, relative to its live grants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionUpdateAvailability)]
pub struct UpdateAvailability {
    /// Newer bundled release version.
    pub version: String,
    /// Whether the newer release is compatible with this Rox build and not revoked.
    pub compatible: bool,
    /// Whether updating to this release adds permissions not yet granted on the install.
    pub widens: bool,
}

/// Identity context of the caller's effective extension set (`GET /extensions/effective`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionEffectiveIdentity)]
pub struct EffectiveIdentity {
    /// Signed-in user id.
    pub user_id: String,
    /// Active team id, when the caller belongs to a team with a profile.
    pub team_id: Option<Uuid>,
    /// Selected (or default) personal profile id.
    pub profile_id: Uuid,
}

/// One enabled, policy-admitted package in the caller's effective set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionEffectivePackage)]
pub struct EffectivePackage {
    /// Package id.
    pub id: String,
    /// Active release version.
    pub version: String,
    /// Winning install id (team install wins over personal install).
    pub install_id: Uuid,
    /// Profile holding the winning install.
    pub profile_id: Uuid,
    /// Live granted capabilities admitted by team policy.
    pub granted_capabilities: Vec<String>,
    /// End of a temporary enable; absent when the package stays on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    /// Whether an agent turned it on for a time.
    #[serde(default)]
    pub enabled_by_agent: bool,
}

/// Web code of the test bundle, served as data to an app build that does not contain it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionTestBundle)]
pub struct TestBundleView {
    /// Package id.
    pub package_id: String,
    /// Release version.
    pub version: String,
    /// The published manifest.
    #[schema(value_type = Object)]
    pub manifest: serde_json::Value,
    /// JavaScript of the sandbox worker.
    pub worker_source: String,
    /// Lower-case hex SHA-256 of `workerSource`.
    pub worker_sha256: String,
}

/// The caller's server-resolved effective set (contract 6.2 & 6.5): team installs win over personal installs,
/// and packages denied by team policy are excluded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionEffectiveSet)]
pub struct EffectiveSet {
    /// Identity the effective set was resolved for.
    pub identity: EffectiveIdentity,
    /// Enabled, policy-admitted packages sorted by package id.
    pub packages: Vec<EffectivePackage>,
    /// Holder of each exclusive slot: `<slot>[:<qualifier>]` to `<package id>/<contribution id>`.
    /// The service picks it; a place without an entry shows its built-in view.
    #[serde(default)]
    pub slot_holders: std::collections::BTreeMap<String, String>,
    /// Per-package contribution ids disabled by the user (U26), keyed by package id.
    #[serde(default)]
    pub disabled_contributions: std::collections::BTreeMap<String, Vec<String>>,
    /// The caller's safe mode record. When set, `packages` and `slot_holders` are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_mode: Option<SafeModeView>,
}

/// An active safe mode record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionSafeMode)]
pub struct SafeModeView {
    /// Why it is on.
    pub reason: crate::domain::safe_mode::SafeModeReason,
    /// Device that reported a launch flag or a crash loop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// Package ids whose load was cut.
    #[serde(default)]
    pub suspects: Vec<String>,
    /// When it started.
    pub entered_at: chrono::DateTime<chrono::Utc>,
}

/// Body of `POST /safe-mode`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionSafeModeEnter)]
pub struct SafeModeEnter {
    /// Why. `agent` is reserved for program callers and answers `invalid_input` here.
    pub reason: crate::domain::safe_mode::SafeModeReason,
    /// Reporting device.
    #[serde(default)]
    pub device_id: Option<String>,
    /// Package ids whose load was cut, for `crash_loop`.
    #[serde(default)]
    pub suspects: Vec<String>,
}

/// Answer of the safe mode endpoints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionSafeModeState)]
pub struct SafeModeState {
    /// The active record, `None` when off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_mode: Option<SafeModeView>,
}

impl From<crate::domain::safe_mode::SafeModeRecord> for SafeModeView {
    fn from(record: crate::domain::safe_mode::SafeModeRecord) -> Self {
        Self {
            reason: record.reason,
            device_id: record.device_id,
            suspects: record.suspects,
            entered_at: record.entered_at,
        }
    }
}

/// One catalog row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionCatalogItem)]
pub struct CatalogItem {
    /// Package id, for example `rox.team-tasks`.
    pub package_id: String,
    /// i18n key of the display name.
    pub name_key: String,
    /// i18n key of the one-line summary.
    pub summary_key: String,
    /// Publisher id.
    pub publisher: String,
    /// Newest release the index allows for this build.
    pub latest_version: String,
    /// Category ids.
    pub categories: Vec<String>,
    /// Installed version in the requested profile, when a profile was given and it is installed.
    pub installed_version: Option<String>,
    /// Compatibility verdict for this build.
    pub compatibility: CompatibilityVerdict,
    /// Whether the latest release is revoked by the signed index.
    pub revoked: bool,
    /// Revocation reason code or message key when `revoked` is true.
    pub revocation_reason: Option<String>,
    /// Team policy verdict for the caller (and requested profile, when given).
    pub policy: PolicyVerdict,
    /// Present for a bot template: installing it makes a bot, not a package of the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotTemplateCard>,
    /// Manifest of the locally signed test bundle, which no app build contains. Absent for every
    /// other package: the app has their manifests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub manifest: Option<serde_json::Value>,
}

/// What the card of a bot template shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBotTemplateCard)]
pub struct BotTemplateCard {
    /// Name per language.
    pub name: BotTemplateText,
    /// Description per language.
    pub description: BotTemplateText,
    /// Avatar as a data URL.
    pub avatar: String,
}

/// A text of a bot template in both of its languages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[schema(as = ExtensionBotTemplateText)]
pub struct BotTemplateText {
    /// English.
    pub en: String,
    /// Russian.
    pub ru: String,
}

impl From<&extension_manifest::LocalizedText> for BotTemplateText {
    fn from(text: &extension_manifest::LocalizedText) -> Self {
        Self {
            en: text.en.clone(),
            ru: text.ru.clone(),
        }
    }
}

/// Request body of the template update route.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionBotUpdateRequest)]
pub struct BotUpdateRequest {
    /// The offered template release.
    pub version: String,
    /// Parts to take from it. The rest stay as they are, and are not offered again for this release.
    pub parts: Vec<BotPart>,
}

/// One page of catalog search.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionCatalogPage)]
pub struct CatalogPage {
    /// Matching items.
    pub items: Vec<CatalogItem>,
    /// Count of all matches.
    pub total: u32,
    /// Count of items in this page.
    pub shown: u32,
}

/// A capability a release requests, with its state in the requested profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPermissionRequirement)]
pub struct PermissionRequirement {
    /// Capability name from the closed vocabulary.
    pub capability: String,
    /// Scope string from the manifest.
    pub scope: String,
    /// i18n key of the reason text the manifest gives.
    pub reason_key: String,
    /// Whether a live grant exists in the requested profile; false without a profile.
    pub granted: bool,
}

/// A separately enabled group of contributions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPart)]
pub struct PartView {
    /// Part id from the manifest.
    pub id: String,
    /// i18n key of the part name.
    pub name_key: String,
    /// Whether the part is enabled in the requested profile.
    pub enabled: bool,
}

/// Package card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPackageDetail)]
pub struct PackageDetail {
    /// Catalog row.
    pub item: CatalogItem,
    /// Releases contained in this build, newest first (at most two, lead decision 2).
    pub bundled_versions: Vec<String>,
    /// Metadata for each bundled release (`publishedAt`, `contentHash`, `revoked`, `revocationReason`).
    pub releases: Vec<ReleaseSummary>,
    /// Parts of the latest release.
    pub parts: Vec<PartView>,
    /// Capabilities of the latest release.
    pub permissions: Vec<PermissionRequirement>,
    /// Package ids the release depends on.
    pub dependencies: Vec<String>,
}

/// Owner kind of a profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionProfileKind)]
pub enum ProfileKind {
    /// Owned by one user.
    Personal,
    /// Owned by one team.
    Team,
}

/// A profile visible to the caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionProfile)]
pub struct ProfileView {
    /// Profile id.
    pub profile_id: Uuid,
    /// Owner kind.
    pub kind: ProfileKind,
    /// Team id of a team profile; absent for a personal profile.
    pub team_id: Option<Uuid>,
    /// Display name the owner chose.
    pub name: String,
    /// Whether this is the user's default personal profile.
    pub is_default: bool,
    /// Whether the caller's sessions use this personal profile now.
    pub selected: bool,
    /// Whether the caller may change it: owner of a personal profile, team `Admin` or `Owner`.
    pub can_manage: bool,
    /// Profile revision; a plan records it and goes stale when it moves.
    pub revision: i64,
    /// Number of live installs.
    pub installs: u32,
    /// Number of live enabled installs.
    pub enabled_installs: u32,
}

/// Kind of one requested change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionChangeKind)]
pub enum ChangeKind {
    /// Add the package to the profile.
    Install,
    /// Turn on the package or some parts.
    Enable,
    /// Turn off the package or some parts; keeps settings and data.
    Disable,
    /// Move to the newer bundled release.
    Update,
    /// Pin the previous bundled release and restore its data snapshot.
    Rollback,
    /// Remove the install; keeps data, revokes grants, writes a tombstone.
    Remove,
    /// Change settings.
    Configure,
    /// Add capabilities.
    Grant,
}

/// One requested change of a plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionChange)]
pub struct Change {
    /// What to do.
    pub kind: ChangeKind,
    /// Package id.
    pub package_id: String,
    /// Target release for `install` and `update`; absent means the newest allowed one.
    #[serde(default)]
    pub version: Option<String>,
    /// Parts for `enable` and `disable`; absent means the whole package.
    #[serde(default)]
    pub parts: Option<Vec<String>>,
    /// Capabilities for `grant`.
    #[serde(default)]
    pub capabilities: Option<Vec<String>>,
    /// New setting values for `configure`; validated against the manifest by the service.
    #[serde(default)]
    #[schema(value_type = Option<Object>)]
    pub settings: Option<serde_json::Value>,
    /// Seconds an `enable` lasts before it turns back, at most 3600.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    /// For the `install` of a bot template: the interface language and the person's time zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotInstall>,
}

/// Request body of the plan route.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionPlanRequest)]
pub struct PlanRequest {
    /// One to 16 changes.
    pub changes: Vec<Change>,
}

/// Whether applying the plan needs a stored consent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionConsentRequirement)]
pub enum ConsentRequirement {
    /// Apply directly.
    NotRequired,
    /// Call the consent route with the digest, then apply.
    Required,
}

/// Restart need after apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionRestartScope)]
pub enum RestartScope {
    /// No restart.
    None,
    /// Reload the web client.
    ClientReload,
    /// Restart the agent session.
    AgentSession,
    /// Restart the computer runtime.
    Computer,
}

/// Who the plan touches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBlastRadius)]
pub struct BlastRadius {
    /// Owner kind of the profile.
    pub profile_kind: ProfileKind,
    /// People whose effective set changes.
    pub members_affected: u32,
    /// Agent teammates whose effective set changes.
    pub agents_affected: u32,
    /// Computers whose runtime registrations change.
    pub computers_affected: u32,
}

/// A capability added or removed by a plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPermissionDelta)]
pub struct PermissionDelta {
    /// Package id.
    pub package_id: String,
    /// Capability name.
    pub capability: String,
    /// Scope string.
    pub scope: String,
}

/// A reason the plan cannot apply, with the package it concerns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionBlocker)]
pub struct Blocker {
    /// Contract 6.6 code, for example `dependency_cycle`.
    pub code: String,
    /// Package id the code concerns.
    pub package_id: String,
}

/// Effects of a plan (contract 6.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPlanEffect)]
pub struct PlanEffect {
    /// Packages the plan installs as dependencies.
    pub new_dependencies: Vec<String>,
    /// Installed packages that depend on a changed one.
    pub dependents_affected: Vec<String>,
    /// Capabilities the plan adds.
    pub permissions_added: Vec<PermissionDelta>,
    /// Capabilities the plan removes.
    pub permissions_removed: Vec<PermissionDelta>,
    /// Whether the plan widens permissions.
    pub widens: bool,
    /// Who the plan touches.
    pub blast_radius: BlastRadius,
    /// Restart need after apply.
    pub restart: RestartScope,
    /// Codes such as `listeners_removed`, `data_kept`.
    pub removal_consequences: Vec<String>,
    /// Team policy decision codes.
    pub policy_decisions: Vec<String>,
    /// Reasons the plan cannot apply; empty when it can.
    pub blocked_by: Vec<Blocker>,
    /// The bot apply creates, when the plan installs a bot template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotPreview>,
}

/// A stored plan. It changes no profile row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPlan)]
pub struct Plan {
    /// Operation row id; the service mints it.
    pub plan_id: Uuid,
    /// Profile the plan targets.
    pub profile_id: Uuid,
    /// Digest the caller sends back with consent and apply.
    pub digest: String,
    /// Changes as normalized by the service.
    pub changes: Vec<Change>,
    /// Effects.
    pub effect: PlanEffect,
    /// Whether a consent row is needed before apply.
    pub consent: ConsentRequirement,
    /// After this instant consent and apply answer `plan_expired`.
    pub expires_at: DateTime<Utc>,
}

/// Request body of consent and of every apply route: the plan and the digest the person saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionPlanConfirmation)]
pub struct ApplyRequest {
    /// Plan id from the plan route.
    pub plan_id: Uuid,
    /// Digest from the plan route.
    pub digest: String,
}

/// Request body of the consent route; the plan id is in the path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionConsentRequest)]
pub struct ConsentRequest {
    /// Digest from the plan route, as the person saw it.
    pub digest: String,
}

/// A stored consent row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionConsentReceipt)]
pub struct ConsentReceipt {
    /// Consent row id.
    pub consent_id: Uuid,
    /// After this instant the consent is unusable.
    pub expires_at: DateTime<Utc>,
}

/// Result class of an apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionApplication)]
pub enum Application {
    /// Committed.
    Applied,
    /// Committed; a restart of `restart` scope is pending.
    RestartPending,
    /// A program asked; a person must confirm. Never returned to a human session.
    ConfirmationRequired,
    /// Refused before any change; `code` says why.
    Refused,
    /// Failed during the operation; `restored` says whether compensation succeeded.
    Failed,
    /// Cancelled before the snapshot.
    Cancelled,
    /// Outcome not yet known; poll later.
    Unknown,
}

/// Result of an apply route. Repeating the call returns the stored result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionApplyOutcome)]
pub struct ApplyOutcome {
    /// Plan id.
    pub plan_id: Uuid,
    /// Result class.
    pub application: Application,
    /// False when the state already equalled the request.
    pub changed: bool,
    /// Code for `refused` and `failed`, such as `activation_failed`.
    pub code: Option<String>,
    /// For `failed`: whether compensation restored the previous state.
    pub restored: Option<bool>,
    /// Restart need.
    pub restart: RestartScope,
    /// Active release after the operation, when installed.
    pub active_version: Option<String>,
    /// The bot the operation created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Uuid>,
}

/// Live grant of one install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPermission)]
pub struct PermissionView {
    /// Install id.
    pub install_id: Uuid,
    /// Package id.
    pub package_id: String,
    /// Capability name.
    pub capability: String,
    /// Scope string.
    pub scope: String,
    /// `self` or `team`.
    pub audience: String,
    /// Release the grant was made for.
    pub granted_for_version: String,
    /// Grant time.
    pub granted_at: DateTime<Utc>,
    /// Expiry, when the grant is time-limited.
    pub expires_at: Option<DateTime<Utc>>,
}

/// Request body of the revoke route.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionRevokeRequest)]
pub struct RevokeRequest {
    /// Caller-minted idempotency key; the same id with another body gives `idempotency_key_reused`.
    pub operation_id: Uuid,
    /// One to 64 capability names.
    pub capabilities: Vec<String>,
}

/// Result of a revoke.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionRevokeOutcome)]
pub struct RevokeOutcome {
    /// Operation id.
    pub operation_id: Uuid,
    /// Capabilities whose grants got `revoked_at`.
    pub revoked: Vec<String>,
    /// Leases moved to `stopping`.
    pub stopped_leases: u32,
    /// Parts deactivated because they need a revoked capability.
    pub deactivated_parts: Vec<String>,
}

/// Diagnostics filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct DiagnosticsQuery {
    /// Limit to one package.
    pub package_id: Option<String>,
}

/// Health status of one install.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = ExtensionHealthStatus)]
pub enum HealthStatus {
    /// Routed and healthy.
    Ok,
    /// Routed with errors.
    Degraded,
    /// Not routed.
    Failed,
}

/// Last operation of an install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionLastOperation)]
pub struct LastOperation {
    /// Operation id.
    pub operation_id: Uuid,
    /// Phase name from contract 6.4.
    pub phase: String,
    /// Error code, when it failed.
    pub code: Option<String>,
}

/// Last error of an install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionLastError)]
pub struct LastError {
    /// Error code.
    pub code: String,
    /// When it happened.
    pub at: DateTime<Utc>,
}

/// Server registration counts of an install.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionRegistrationCounts)]
pub struct RegistrationCounts {
    /// Agent tools.
    pub agent_tools: u32,
    /// Server event handlers.
    pub server_event_handlers: u32,
    /// Background tasks.
    pub background_tasks: u32,
    /// Executor adapters.
    pub executor_adapters: u32,
}

/// Lease counts of an install.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionLeaseCounts)]
pub struct LeaseCounts {
    /// Active leases.
    pub active: u32,
    /// Leases whose cleanup is due.
    pub cleanup_due: u32,
}

/// Most recent crash or render error report for an install (U17).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionCrashReport)]
pub struct CrashReportView {
    /// Contribution id where the error occurred.
    pub contribution_id: String,
    /// Short error summary.
    pub error_message: String,
    /// When the error occurred.
    pub occurred_at: DateTime<Utc>,
}

/// Request body of `POST /profiles/{profile}/diagnostics/reports` (U17).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionHealthReportInput)]
pub struct HealthReportInput {
    /// Package id reporting health or a crash.
    pub package_id: String,
    /// Contribution id where the error or timing occurred.
    pub contribution_id: String,
    /// Optional error message.
    #[serde(default)]
    pub error_message: Option<String>,
    /// Optional activation duration in milliseconds.
    #[serde(default)]
    pub activation_ms: Option<u32>,
    /// Optional loaded chunk size in bytes.
    #[serde(default)]
    pub chunk_bytes: Option<u64>,
}

/// Server health record of one install (contract 14). Codes only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionInstallHealth)]
pub struct InstallHealth {
    /// Install id.
    pub install_id: Uuid,
    /// Package id.
    pub package_id: String,
    /// Durable row state: `installing`, `installed`, `needs_attention`, `removing`, `removed`.
    pub state: String,
    /// Durable state stored in Postgres (`installed`, `needs_attention`, `removed`).
    #[serde(default)]
    pub saved_state: String,
    /// Live activation state (`active`, `disabled`, `waiting_dependency`, `failed`, `suspended`).
    #[serde(default)]
    pub activation_state: String,
    /// Enabled flag.
    pub enabled: bool,
    /// Restart need.
    pub restart_pending: RestartScope,
    /// Active release.
    pub active_version: Option<String>,
    /// Previous release, the rollback target.
    pub previous_version: Option<String>,
    /// Health status.
    pub status: HealthStatus,
    /// Last operation.
    pub last_operation: Option<LastOperation>,
    /// Last error.
    pub last_error: Option<LastError>,
    /// Last recorded activation duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_ms: Option<u32>,
    /// Last recorded bundle chunk size in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chunk_bytes: Option<u64>,
    /// Most recent crash report, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_crash_report: Option<CrashReportView>,
    /// Directed dependency edges with satisfaction status.
    #[serde(default)]
    pub dependency_edges: Vec<crate::domain::dependencies::DependencyEdge>,
    /// Server registration counts.
    pub registrations: RegistrationCounts,
    /// Lease counts.
    pub leases: LeaseCounts,
    /// Newer release available in the catalog, with compatibility and permission-widening flags.
    pub available_update: Option<UpdateAvailability>,
    /// Team policy verdict for this package in the profile.
    pub policy: PolicyVerdict,
}

/// Resolved exclusive slot holder entry and human override choice (U14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionSlotHolderEntry)]
pub struct SlotHolderEntry {
    /// `<slot>` or `<slot>:<qualifier>`.
    pub holder_key: String,
    /// Exclusive slot id.
    pub slot_id: String,
    /// Qualifier (empty string for unqualified slot).
    pub qualifier: String,
    /// Effective winner `<package>/<contribution>`, or `None` when built-in renders.
    pub winner: Option<String>,
    /// Enabled candidate package ids claiming this holder key.
    pub candidates: Vec<String>,
    /// Stored human override (`auto`, `builtin`, or `<package_id>`).
    pub choice: String,
}

/// Request body of `PUT /profiles/{profile}/slot-holders` (U14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionSetSlotHolderRequest)]
pub struct SetSlotHolderRequest {
    /// Exclusive slot id.
    pub slot_id: String,
    /// Qualifier (empty string for unqualified slot).
    #[serde(default)]
    pub qualifier: String,
    /// Choice: `auto`, `builtin`, or `<package_id>`.
    pub choice: String,
}

/// Extension pack summary exposed by `GET /packs` (U19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPack)]
pub struct PackView {
    /// Pack id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Short summary.
    pub description: String,
    /// Package ids in install order.
    pub packages: Vec<String>,
}

/// Request body of `POST /profiles/{profile}/packs/plan` (U19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionPackPlanRequest)]
pub struct PackPlanRequest {
    /// Pack id to install atomically.
    pub pack_id: String,
}

/// One step of an atomic pack install or rollback plan (U19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPackPlanStep)]
pub struct PackPlanStepView {
    /// Package id.
    pub package_id: String,
    /// `install` or `remove`.
    pub kind: String,
}

/// Atomic install and rollback plan for an extension pack (U19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionPackPlan)]
pub struct PackPlanView {
    /// Pack id.
    pub pack_id: String,
    /// Forward install steps.
    pub steps: Vec<PackPlanStepView>,
    /// Reverse-order rollback steps.
    pub rollback_steps: Vec<PackPlanStepView>,
    /// Packages missing from the catalog.
    pub missing_packages: Vec<String>,
    /// Packages already installed in the profile.
    pub already_installed: Vec<String>,
}

/// Active theme stored for one profile (U20).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionActiveTheme)]
pub struct ActiveThemeView {
    /// Package supplying the active theme.
    pub package_id: String,
    /// Theme contribution id.
    pub theme_id: String,
    /// Validated CSS custom property map.
    pub tokens: std::collections::BTreeMap<String, String>,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Request body of `PUT /profiles/{profile}/theme` (U20).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionSetActiveThemeRequest)]
pub struct SetActiveThemeRequest {
    /// Package id, or `None` to reset to the built-in theme.
    #[serde(default)]
    pub package_id: Option<String>,
    /// Theme contribution id, required when `package_id` is set.
    #[serde(default)]
    pub theme_id: Option<String>,
    /// CSS custom property token map validated against WCAG `>= 4.5:1`.
    #[serde(default)]
    pub tokens: std::collections::BTreeMap<String, String>,
}

/// Per-contribution toggle state (U26).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionContributionToggle)]
pub struct ContributionToggleView {
    /// Contribution id inside the package.
    pub contribution_id: String,
    /// True when individually disabled.
    pub disabled: bool,
    /// Last updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Request body of `PUT /profiles/{profile}/packages/{package}/contributions/{contribution}` (U26).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = ExtensionSetContributionToggleRequest)]
pub struct SetContributionToggleRequest {
    /// True to disable this contribution while keeping the package installed.
    pub disabled: bool,
}

/// Audit page request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, utoipa::IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct AuditQuery {
    /// Opaque cursor from the previous page.
    pub cursor: Option<String>,
    /// Page size, 1 to 200; default 50.
    pub limit: Option<u32>,
    /// Limit to one package.
    pub package_id: Option<String>,
}

/// One audit row. Codes and opaque ids only (contract 8.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionAuditEntry)]
pub struct AuditEntry {
    /// Row id.
    pub id: Uuid,
    /// When it happened.
    pub occurred_at: DateTime<Utc>,
    /// Correlation id joining rows of one flow.
    pub correlation_id: Option<Uuid>,
    /// Operation id.
    pub operation_id: Option<Uuid>,
    /// Acting user id; shown only to profile managers.
    pub actor_id: Option<String>,
    /// Install id.
    pub install_id: Option<Uuid>,
    /// Package id.
    pub package_id: Option<String>,
    /// Release.
    pub version: Option<String>,
    /// Action from contract 8.5.
    pub action: String,
    /// `allow` or `deny`.
    pub decision: String,
    /// Contract 6.6 code.
    pub result_code: Option<String>,
}

/// One audit page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ExtensionAuditPage)]
pub struct AuditPage {
    /// Rows, newest first.
    pub entries: Vec<AuditEntry>,
    /// Cursor of the next page; absent on the last page.
    pub next_cursor: Option<String>,
}
