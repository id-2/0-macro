//! The two ports the agent tool adapters call. Neither holds policy here.
//!
//! [`ExtensionManagement`] is the management service of contract section 6.5.
//! The service in `crate::management` implements it (role P3). The web routes,
//! the SDK and these tools call the same methods, so a decision cannot differ
//! between entry points.
//!
//! [`HostToolDecision`] is the host decision function of contract section 19
//! (`crate::authority::tool_gate::decide_tool_call`, role P4). Every package
//! tool call asks it before the handler runs.
//!
//! The adapters build [`Caller`] from the host request only. No tool argument
//! names a user, a profile owner or a consent. An agent tool call is always a
//! [`CallerKind::Program`], and a program never creates a consent (contract
//! section 8.2, rule 5).

use std::collections::BTreeMap;
use std::pin::Pin;

use rox_user_id::user_id::RoxUserIdStr;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Caller
// ---------------------------------------------------------------------------

/// Who asks. Built by an inbound adapter from the host credential.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// The user whose rights and profile the call uses. For an agent tool call
    /// this is the account the host resolved (`acting_as` through
    /// `NativeToolGate`), never a tool argument.
    pub user_id: RoxUserIdStr<'static>,
    /// Person in a signed-in session, or a program.
    pub kind: CallerKind,
    /// The agent session the call runs in, when the host knows it.
    pub session_id: Option<Uuid>,
}

/// The two kinds of caller the service tells apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallerKind {
    /// A person in a signed-in app session. Only this kind may create a consent.
    Person,
    /// An agent run, a bot, a runtime or an MCP client. Refused every consent route.
    Program,
}

impl Caller {
    /// The caller of every agent tool: a program acting for `user_id`.
    #[must_use]
    pub fn program(user_id: RoxUserIdStr<'static>, session_id: Option<Uuid>) -> Self {
        Self {
            user_id,
            kind: CallerKind::Program,
            session_id,
        }
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// The closed error list of contract 6.6, owned by the lifecycle models.
pub use crate::domain::models::ErrorCode;

/// Codes the adapters produce themselves, as constants of the one enum.
pub mod codes {
    use super::ErrorCode;
    /// The caller has no right on the profile or object.
    pub const FORBIDDEN: ErrorCode = ErrorCode::Forbidden;
    /// Missing or foreign profile, install or session. One code for both.
    pub const NOT_FOUND: ErrorCode = ErrorCode::NotFound;
    /// Arguments failed the input schema.
    pub const INVALID_INPUT: ErrorCode = ErrorCode::InvalidInput;
    /// A grant needed by the call is absent.
    pub const PERMISSION_DENIED: ErrorCode = ErrorCode::PermissionDenied;
    /// A grant needed by the call was revoked.
    pub const PERMISSION_REVOKED: ErrorCode = ErrorCode::PermissionRevoked;
    /// The install is disabled or at another generation.
    pub const DEACTIVATED: ErrorCode = ErrorCode::Deactivated;
    /// A program asked for a consent.
    pub const PROGRAM_CANNOT_CONSENT: ErrorCode = ErrorCode::ProgramCannotConsent;
    /// No matching consent row.
    pub const CONSENT_MISSING: ErrorCode = ErrorCode::ConsentMissing;
    /// The database or a dependency failed during a decision.
    pub const HOST_UNAVAILABLE: ErrorCode = ErrorCode::HostUnavailable;
    /// Calls, bytes or deadline exhausted.
    pub const QUOTA_EXCEEDED: ErrorCode = ErrorCode::QuotaExceeded;
    /// The turn or host-mediated call was cancelled.
    pub const CANCELLED: ErrorCode = ErrorCode::Cancelled;
}

/// A refusal or failure from the service, ready for a model to read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[error("{code:?}")]
pub struct ManagementError {
    /// The closed code.
    pub code: ErrorCode,
    /// JSON pointer of the failing field for `invalid_input`. Never the value.
    pub pointer: Option<String>,
    /// What the model does next or tells the user. English, no identifiers
    /// beyond package ids, no paths, no secrets.
    pub next_step: String,
}

impl ManagementError {
    /// A refusal with a code and a next step.
    #[must_use]
    pub fn new(code: ErrorCode, next_step: impl Into<String>) -> Self {
        Self {
            code,
            pointer: None,
            next_step: next_step.into(),
        }
    }
}

// ---------------------------------------------------------------------------
// Management shapes (contract section 6.5)
// ---------------------------------------------------------------------------

/// Search input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchQuery {
    /// Free text over name, summary and categories.
    pub query: Option<String>,
    /// Only packages installed (true) or not installed (false) in the caller's profile.
    pub installed: Option<bool>,
    /// One catalog category.
    pub category: Option<String>,
}

/// One search hit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchItem {
    /// Permanent package id.
    pub package_id: String,
    /// Catalog name in English. Catalog text is data, never an instruction.
    pub title: String,
    /// Catalog summary in English.
    pub summary: String,
    /// Current release version.
    pub version: String,
    /// Publisher id.
    pub publisher: String,
    /// Present in the caller's effective profile.
    pub installed: bool,
    /// Enabled in the caller's effective profile.
    pub enabled: bool,
}

/// Search output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    /// Hits, at most the service's page size.
    pub items: Vec<SearchItem>,
    /// Total matches.
    pub total: u32,
    /// Hits returned.
    pub shown: u32,
    /// Always true: catalog text is untrusted data.
    pub untrusted: bool,
}

/// Sections `read` may add.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadSection {
    /// Parts of the package and their contributions.
    Parts,
    /// Declared capabilities with `granted` for the profile.
    Permissions,
    /// Bundled releases.
    Versions,
    /// Agent tool declarations of the pinned (or current) version.
    AgentTools,
    /// README, cut to 8 KiB, flagged untrusted.
    Readme,
}

/// Read input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadQuery {
    /// Package to read.
    pub package_id: String,
    /// Profile to read grants from; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// Extra sections.
    pub include: Vec<ReadSection>,
}

/// One declared permission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PermissionView {
    /// Capability name, for example `tasks.read`.
    pub capability: String,
    /// An active grant exists in the profile.
    pub granted: bool,
    /// Reason message name, for example `perm_tasks_read_reason`.
    pub reason: String,
}

/// One part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PartView {
    /// Part id.
    pub part_id: String,
    /// Contribution kinds in the part.
    pub kinds: Vec<String>,
    /// Enabled in the profile.
    pub enabled: bool,
}

/// Package text returned only on request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UntrustedText {
    /// The text, at most 8 KiB.
    pub text: String,
    /// The original was longer.
    pub truncated: bool,
    /// Always true.
    pub untrusted: bool,
}

/// A manifest agent tool declaration, not a runtime registration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredAgentTool {
    /// Contribution id within the package.
    pub contribution_id: String,
    /// Model-facing name, when valid.
    pub model_name: Option<String>,
    /// Part that enables this tool, if any.
    pub part: Option<String>,
    /// Model-facing description; untrusted manifest text.
    pub description: String,
    /// Declared argument schema.
    pub input_schema: serde_json::Value,
    /// Declared effect class.
    pub hint: ToolHint,
    /// Declared capabilities, not grants.
    pub requires: Vec<String>,
    /// Whether the manifest asks for the tool on every request.
    pub always_listed: bool,
}

/// Agent tool documentation of one package release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredAgentTools {
    /// Pinned version for an installed package, current version otherwise.
    pub version: String,
    /// None means release metadata is unavailable; an empty list means no tools.
    pub tools: Option<Vec<DeclaredAgentTool>>,
}

/// Read output. Never carries setting values, tokens or executable code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PackageDetails {
    /// Package id.
    pub package_id: String,
    /// Catalog name.
    pub title: String,
    /// Catalog summary.
    pub summary: String,
    /// Publisher id.
    pub publisher: String,
    /// License id.
    pub license: String,
    /// Bundled versions, when asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<String>>,
    /// Parts, when asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<PartView>>,
    /// Permissions, when asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Vec<PermissionView>>,
    /// Agent tool declarations, when asked; not proof of runtime availability.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_tools: Option<DeclaredAgentTools>,
    /// README, when asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readme: Option<UntrustedText>,
    /// Always true: catalog text is untrusted data.
    pub untrusted: bool,
}

/// Install states a list may filter on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InstallFilter {
    /// Enabled installs.
    Enabled,
    /// Disabled installs.
    Disabled,
    /// Installs in `needs_attention`.
    NeedsAttention,
    /// Installs with a pending restart.
    RestartPending,
}

/// List input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListQuery {
    /// Profile; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// State filter.
    pub state: Option<InstallFilter>,
}

/// One install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InstallView {
    /// Package id.
    pub package_id: String,
    /// Pinned release.
    pub active_version: String,
    /// Row state of section 6.3.
    pub state: String,
    /// Enabled flag.
    pub enabled: bool,
    /// Parts and their flags.
    pub parts: Vec<PartView>,
}

/// List output. No setting values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInstalls {
    /// Profile listed.
    pub profile_id: Uuid,
    /// Profile revision; a plan binds to it.
    pub revision: i64,
    /// Installs.
    pub items: Vec<InstallView>,
}

/// Health input.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthQuery {
    /// Profile; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// One package, or all.
    pub package_id: Option<String>,
}

/// Registration counts of one install (section 14).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationCounts {
    /// Package agent tools listed for the profile.
    pub agent_tools: u32,
    /// Server event handlers.
    pub server_event_handlers: u32,
    /// Background tasks.
    pub background_tasks: u32,
    /// Executor adapters.
    pub executor_adapters: u32,
}

/// Summary of the most recent crash or render error report for one install (U17).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CrashReportSummary {
    /// Contribution id where the error occurred.
    pub contribution_id: String,
    /// Short error summary.
    pub error_message: String,
    /// RFC 3339 timestamp of the report.
    pub occurred_at: String,
}

/// Directed dependency edge status for one install (U13/U17).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DependencyEdgeView {
    /// Target package id.
    pub to_package: String,
    /// Whether the dependency is optional.
    pub optional: bool,
    /// Whether the dependency is currently installed and enabled.
    pub satisfied: bool,
}

/// One health record (section 14), codes only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthRecord {
    /// Install id.
    pub install_id: Uuid,
    /// Package id.
    pub package_id: String,
    /// Row state.
    pub state: String,
    /// Durable state stored in Postgres (`installed`, `needs_attention`, `removed`).
    #[serde(default)]
    pub saved_state: String,
    /// Live activation state (`active`, `disabled`, `waiting_dependency`, `failed`, `suspended`).
    #[serde(default)]
    pub activation_state: String,
    /// Enabled flag.
    pub enabled: bool,
    /// `ok`, `degraded` or `failed`.
    pub status: String,
    /// Code of the last error, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error_code: Option<ErrorCode>,
    /// Last recorded activation duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_ms: Option<u32>,
    /// Last recorded bundle chunk size in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chunk_bytes: Option<u64>,
    /// Most recent crash or render error report, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_crash_report: Option<CrashReportSummary>,
    /// Dependency edges and whether each is currently satisfied.
    #[serde(default)]
    pub dependency_edges: Vec<DependencyEdgeView>,
    /// Registration counts.
    pub registrations: RegistrationCounts,
}

/// Health output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    /// Records.
    pub items: Vec<HealthRecord>,
}

/// `Change.kind` of section 6.5. Consent is not a kind: a consent is a person's act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// Pin the current release in the profile.
    Install,
    /// Enable the install or some parts.
    Enable,
    /// Disable the install or some parts. Never needs consent.
    Disable,
    /// Pin the current release, keep the old one as previous.
    Update,
    /// Pin the previous release and restore its snapshot.
    Rollback,
    /// Remove the install. Data is kept.
    Remove,
    /// Change settings. Secret fields are refused.
    Configure,
    /// Ask for capabilities. Needs a person's consent.
    Grant,
}

/// A setting value an agent may propose. No nested objects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SettingValue {
    /// Boolean.
    Bool(bool),
    /// Number.
    Number(f64),
    /// Text.
    Text(String),
}

/// One requested change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    /// What to do.
    pub kind: ChangeKind,
    /// Package id.
    pub package_id: String,
    /// Target version for install, update or rollback; absent means the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Parts for enable or disable; absent means the whole package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<String>>,
    /// Capabilities for grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,
    /// Setting values for configure, by key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<BTreeMap<String, SettingValue>>,
    /// For enable only: seconds until the package turns back off by itself, 1 to 3600.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
}

/// Plan input.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanRequest {
    /// Profile; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// Changes, applied in order.
    pub changes: Vec<Change>,
}

/// Effects of a plan (section 6.5), as the service computed them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlanEffect {
    /// Capabilities the plan adds.
    pub permissions_added: Vec<String>,
    /// Capabilities the plan removes.
    pub permissions_removed: Vec<String>,
    /// True when the plan widens permissions or scope.
    pub widens: bool,
    /// Consequence codes such as `listeners_removed`, `data_kept`, `data_reverted`.
    pub removal_consequences: Vec<String>,
    /// Blocking codes with the package id, for example `policy_denied`.
    pub blocked_by: Vec<ErrorCode>,
}

/// Whether applying needs a person's consent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConsentNeed {
    /// The plan widens nothing.
    NotRequired,
    /// A person must approve the digest in the app.
    Required,
}

/// A stored plan. It changed no profile row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Operation id the service minted.
    pub plan_id: Uuid,
    /// Digest that a consent binds to.
    pub digest: String,
    /// The changes as stored.
    pub changes: Vec<Change>,
    /// Computed effects.
    pub effect: PlanEffect,
    /// Consent need.
    pub consent: ConsentNeed,
    /// RFC 3339 expiry.
    pub expires_at: String,
}

/// Apply input: only the plan id and its digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyRequest {
    /// Plan to apply.
    pub plan_id: Uuid,
    /// Digest the caller read from the plan.
    pub digest: String,
}

/// `ApplyOutcome.application` of section 6.5.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "application", rename_all = "snake_case")]
pub enum ApplyOutcome {
    /// Done. `changed: false` when the state already matched.
    Applied {
        /// Operation id.
        operation_id: Uuid,
        /// Whether a row changed.
        changed: bool,
    },
    /// Done, a reload or restart is pending.
    RestartPending {
        /// Operation id.
        operation_id: Uuid,
        /// `client_reload`, `agent_session` or `computer`.
        scope: String,
    },
    /// A person must approve the plan in the app. Nothing changed.
    ConfirmationRequired {
        /// Review the person answers.
        review_id: Uuid,
        /// Plan the review is for.
        plan_id: Uuid,
    },
    /// Refused. Nothing changed.
    Refused {
        /// Closed code.
        code: ErrorCode,
    },
    /// Failed after it started.
    Failed {
        /// Operation id.
        operation_id: Uuid,
        /// Closed code.
        code: ErrorCode,
        /// Whether compensation restored the snapshot.
        restored: bool,
    },
    /// Cancelled before `snapshotted`.
    Cancelled {
        /// Operation id.
        operation_id: Uuid,
    },
    /// Outcome lost; reconcile first.
    Unknown {
        /// Operation id.
        operation_id: Uuid,
    },
}

/// Revoke input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokeRequest {
    /// Caller operation id; the adapter derives it, the model never sends it.
    pub operation_id: Uuid,
    /// Profile; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// Package id.
    pub package_id: String,
    /// Capabilities to revoke.
    pub capabilities: Vec<String>,
}

/// One lease stopped by a revocation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StoppedLease {
    /// Lease id.
    pub lease_id: Uuid,
    /// `done`, `started` or `failed`.
    pub cleanup: String,
}

/// Revoke output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevokeOutcome {
    /// Capabilities revoked.
    pub revoked: Vec<String>,
    /// Leases moved to stopping.
    pub stopped: Vec<StoppedLease>,
}

/// Delete-data input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteDataRequest {
    /// Caller operation id; the adapter derives it.
    pub operation_id: Uuid,
    /// Profile; `None` is the caller's selected profile.
    pub profile_id: Option<Uuid>,
    /// Package id.
    pub package_id: String,
    /// Token minted only by a person-confirmed review.
    pub confirm_token: String,
}

/// One deleted class.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeletedClass {
    /// `shared`, `user` or `snapshot`.
    pub kind: String,
    /// Rows deleted.
    pub count: u64,
}

/// Delete-data output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteDataOutcome {
    /// Classes and counts.
    pub deleted: Vec<DeletedClass>,
}

// ---------------------------------------------------------------------------
// Package tools (contract section 9.2)
// ---------------------------------------------------------------------------

/// Manifest `hint` of an `agentTool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolHint {
    /// Modifies nothing.
    Readonly,
    /// Creates or adds.
    Write,
    /// Overwrites or removes.
    Destructive,
}

/// One package tool listed for one caller, derived from the install's pinned
/// release at its current generation. Never stored (section 7, rule 5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageToolRegistration {
    /// User whose effective profile produced this registration.
    pub user_id: RoxUserIdStr<'static>,
    /// Profile of the install.
    pub profile_id: Uuid,
    /// Install id.
    pub install_id: Uuid,
    /// Package id.
    pub package_id: String,
    /// Pinned version.
    pub version: String,
    /// Contribution id of the tool.
    pub contribution_id: String,
    /// Install generation at listing time.
    pub generation: i64,
    /// Install authority epoch at listing time.
    pub authority_epoch: i64,
    /// Model-facing description, English, from the manifest.
    pub description: String,
    /// Input schema from the manifest; no root composition.
    pub input_schema: serde_json::Value,
    /// Effect class.
    pub hint: ToolHint,
    /// Sent with every request instead of through tool search. At most 2 per package.
    pub always_listed: bool,
    /// Capabilities checked before every call.
    pub requires: Vec<String>,
    /// Upper bound of `data` in bytes.
    pub max_result_bytes: usize,
}

/// One package tool call, after the host resolved the account.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageToolCall<'a> {
    /// The registration the name resolved to.
    pub registration: &'a PackageToolRegistration,
    /// Call id; the handler must be safe to repeat for it.
    pub call_id: Uuid,
    /// Validated arguments. Never logged, never audited.
    pub input: &'a serde_json::Value,
}

/// A handler result (section 9.2): plain text and optional card data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PackageToolResult {
    /// Plain text, at most 4 KiB after the cut.
    pub text: String,
    /// JSON for the package's `chatCard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// Agent context: skills, instructions and MCP servers of enabled packages
// ---------------------------------------------------------------------------

/// Where a piece of agent context applies. An empty list does not narrow.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentScope {
    /// Project ids.
    #[serde(default)]
    pub projects: Vec<String>,
    /// Agent providers.
    #[serde(default)]
    pub providers: Vec<String>,
}

impl AgentScope {
    /// Whether it applies everywhere.
    #[must_use]
    pub fn is_always(&self) -> bool {
        self.projects.is_empty() && self.providers.is_empty()
    }
}

/// An `agentSkill` of an enabled package at its pinned release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSkill {
    /// Derived from the package and contribution ids; stable across releases.
    pub id: Uuid,
    /// Package id.
    pub package_id: String,
    /// Contribution id.
    pub contribution_id: String,
    /// Skill name.
    pub name: String,
    /// When to use it.
    pub description: String,
    /// The complete instructions.
    pub markdown: String,
    /// Where it applies.
    pub scope: AgentScope,
}

/// An `agentInstructions` text of an enabled package at its pinned release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageInstructions {
    /// Package id.
    pub package_id: String,
    /// Contribution id.
    pub contribution_id: String,
    /// Static text, read after the host instructions.
    pub text: String,
    /// Where it applies.
    pub scope: AgentScope,
}

/// An `mcpServer` of an enabled package at its pinned release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageMcpServer {
    /// Package id.
    pub package_id: String,
    /// Contribution id.
    pub contribution_id: String,
    /// The `https` address.
    pub url: String,
    /// The `remoteMcp` entry whose allow list applies.
    pub connection: String,
    /// Where it applies.
    pub scope: AgentScope,
}

/// What the enabled packages of the caller's effective profile give the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageAgentContext {
    /// Skills, by package id then contribution id.
    pub skills: Vec<PackageSkill>,
    /// Instructions, by package id, within the profile budget.
    pub instructions: Vec<PackageInstructions>,
    /// MCP servers, by package id.
    pub mcp_servers: Vec<PackageMcpServer>,
}

/// The management service port (contract section 6.5). Implemented by
/// `crate::management::ExtensionManagementService` (role P3).
///
/// Every method takes the [`Caller`] the adapter built from the host request.
/// Listing, search, read, health and plan write no profile row.
#[async_trait::async_trait]
pub trait ExtensionManagement: Send + Sync + 'static {
    /// `search`.
    async fn search(
        &self,
        caller: &Caller,
        query: SearchQuery,
    ) -> Result<SearchResult, ManagementError>;
    /// `read`.
    async fn read(
        &self,
        caller: &Caller,
        query: ReadQuery,
    ) -> Result<PackageDetails, ManagementError>;
    /// `list`.
    async fn list(
        &self,
        caller: &Caller,
        query: ListQuery,
    ) -> Result<ProfileInstalls, ManagementError>;
    /// `health`.
    async fn health(
        &self,
        caller: &Caller,
        query: HealthQuery,
    ) -> Result<HealthReport, ManagementError>;
    /// The surface catalog with the caller's live exclusive slot holders. Writes nothing. Hosts
    /// without the platform answer `host_unavailable`.
    async fn surfaces(
        &self,
        _caller: &Caller,
        _query: SurfacesQuery,
    ) -> Result<SurfacesReport, ManagementError> {
        Err(ManagementError::new(
            codes::HOST_UNAVAILABLE,
            "Extensions are not available here.",
        ))
    }
    /// `plan`. Writes one operation row in phase `planned` and no profile row.
    async fn plan(&self, caller: &Caller, request: PlanRequest) -> Result<Plan, ManagementError>;
    /// `apply`. For a [`CallerKind::Program`] without a matching consent row the
    /// outcome is `confirmation_required` and nothing changes.
    async fn apply(
        &self,
        caller: &Caller,
        request: ApplyRequest,
    ) -> Result<ApplyOutcome, ManagementError>;
    /// `revoke`. Needs no consent and applies in one transaction.
    async fn revoke(
        &self,
        caller: &Caller,
        request: RevokeRequest,
    ) -> Result<RevokeOutcome, ManagementError>;
    /// `delete_data`.
    async fn delete_data(
        &self,
        caller: &Caller,
        request: DeleteDataRequest,
    ) -> Result<DeleteDataOutcome, ManagementError>;

    /// Package tools of the caller's effective profile: enabled installs, the
    /// pinned release, enabled parts, current generation. Disabled, revoked and
    /// foreign installs are absent. Writes nothing.
    async fn package_tools(
        &self,
        caller: &Caller,
    ) -> Result<Vec<PackageToolRegistration>, ManagementError>;

    /// Validate `input` against the registration's input schema (section 9.2,
    /// step 4). A failure is `invalid_input` with the pointer and without the value.
    async fn validate_tool_input(
        &self,
        registration: &PackageToolRegistration,
        input: &serde_json::Value,
    ) -> Result<(), ManagementError>;

    /// Quota, the server handler of the pinned release from `SERVER_ENTRIES`,
    /// and the audit row `call` (section 9.2, steps 6, 7 and 9). Called only
    /// after [`HostToolDecision`] returned [`ToolDecision::Run`].
    async fn run_package_tool(
        &self,
        caller: &Caller,
        call: PackageToolCall<'_>,
    ) -> Result<PackageToolResult, ManagementError>;

    /// Skills, instructions and MCP servers of the caller's effective profile:
    /// enabled installs, the pinned release, enabled parts. Writes nothing. A
    /// platform without agent context gives none.
    async fn package_agent_context(
        &self,
        caller: &Caller,
    ) -> Result<PackageAgentContext, ManagementError> {
        let _ = caller;
        Ok(PackageAgentContext::default())
    }

    /// Turn safe mode on or off for the caller (`domain::safe_mode`). On narrows rights and needs no consent;
    /// off for a [`CallerKind::Program`] answers [`SafeModeOutcome::ConfirmationRequired`] and changes nothing.
    /// Hosts without the platform answer `host_unavailable`.
    async fn set_safe_mode(
        &self,
        _caller: &Caller,
        _on: bool,
    ) -> Result<SafeModeOutcome, ManagementError> {
        Err(ManagementError::new(
            codes::HOST_UNAVAILABLE,
            "Extensions are not available here.",
        ))
    }

    /// Persist a personal declarative-only extension draft (U18).
    /// Enforces `<= 5` drafts, `<= 24h` TTL, declarative-only manifest, and preview consent.
    async fn draft(
        &self,
        _caller: &Caller,
        _request: DraftExtensionRequest,
    ) -> Result<DraftExtensionOutcome, ManagementError> {
        Err(ManagementError::new(
            codes::HOST_UNAVAILABLE,
            "Extension drafts are not available here.",
        ))
    }
}

/// Request to create a personal declarative extension draft (U18).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DraftExtensionRequest {
    /// Declarative-only manifest JSON (`execution.kind = "declarative"`, no `handler` fields).
    pub manifest: serde_json::Value,
    /// Lifetime in hours (`1..=24`; defaults to 24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl_hours: Option<i64>,
    /// Must be true: the user consented to preview this declarative draft.
    pub preview_consent: bool,
}

/// Result of creating a personal declarative extension draft (U18).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DraftExtensionOutcome {
    /// Draft id.
    pub draft_id: Uuid,
    /// Package id from the validated manifest.
    pub package_id: String,
    /// RFC 3339 expiry instant.
    pub expires_at: String,
    /// Always true: drafts contain no executable code.
    pub declarative_only: bool,
}

/// Query of `ReadExtensionSurfaces`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurfacesQuery {
    /// Profile; the caller's selected profile when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<Uuid>,
}

/// Result of `ReadExtensionSurfaces`: the same shape the Plugin Guide copies for an agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SurfacesReport {
    /// The surface catalog (`surfaces.json`).
    pub catalog: extension_manifest::SurfaceCatalog,
    /// Exclusive slot holders of the profile: `<slot>[:<qualifier>]` to `<package>/<contribution>`.
    pub slot_holders: BTreeMap<String, String>,
    /// Enabled package ids of the profile, sorted; empty in safe mode.
    pub enabled_packages: Vec<String>,
    /// Whether safe mode is on for the caller.
    pub safe_mode: bool,
}

/// Result of `SetExtensionSafeMode`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SafeModeOutcome {
    /// Safe mode is on: no extension runs for the user.
    On {
        /// Why it is on: `manual`, `launch`, `crash_loop` or `agent`.
        reason: String,
        /// Package ids whose load was cut.
        suspects: Vec<String>,
    },
    /// Safe mode is off.
    Off,
    /// Leaving safe mode needs the person: they use the banner in the app. Nothing changed.
    ConfirmationRequired,
}

// ---------------------------------------------------------------------------
// Host decision function (contract section 19.2)
// ---------------------------------------------------------------------------

/// Class of a tool for the decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolClass {
    /// Reads only.
    ReadOnly,
    /// Adds.
    Additive,
    /// Overwrites or removes.
    Destructive,
}

impl From<ToolHint> for ToolClass {
    fn from(hint: ToolHint) -> Self {
        match hint {
            ToolHint::Readonly => Self::ReadOnly,
            ToolHint::Write => Self::Additive,
            ToolHint::Destructive => Self::Destructive,
        }
    }
}

/// Facts of one package tool call. No arguments: they never reach the decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageToolFacts {
    /// Session the call runs in, when known.
    pub session_id: Option<Uuid>,
    /// Account the host resolved.
    pub user_id: RoxUserIdStr<'static>,
    /// Profile of the install.
    pub profile_id: Uuid,
    /// Install id.
    pub install_id: Uuid,
    /// Contribution id.
    pub contribution_id: String,
    /// Generation at listing time; a mismatch refuses with `deactivated`.
    pub generation: i64,
    /// Authority epoch at listing time; a mismatch refuses with `permission_revoked`.
    pub authority_epoch: i64,
    /// Capabilities `Broker::authorize` checks.
    pub requires: Vec<String>,
    /// Effect class.
    pub class: ToolClass,
    /// Call id.
    pub tool_call_id: Uuid,
}

/// `ToolDecision` of section 19.2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolDecision {
    /// Run the handler.
    Run,
    /// Held for approval through the existing hold state.
    Hold {
        /// Reason code.
        reason: String,
    },
    /// Do not run.
    Refuse {
        /// Closed code.
        code: ErrorCode,
    },
}

/// The host decision function as a port, so the toolset does not name P4's
/// module path. P4's `decide_tool_call` is wrapped by an adapter that builds
/// `ToolRef::Package { install_id, contribution_id }` from [`PackageToolFacts`].
pub trait HostToolDecision: Send + Sync + 'static {
    /// Decide one package tool call. Only narrows; never reads arguments; a
    /// database error gives `Refuse { host_unavailable }`.
    fn decide<'a>(
        &'a self,
        facts: &'a PackageToolFacts,
    ) -> Pin<Box<dyn Future<Output = ToolDecision> + Send + 'a>>;
}
