//! Lifecycle models: profiles, installs, plans, operations and the closed list
//! of error codes.
//!
//! Every identifier is a newtype (CS-10). Every closed set of strings is an
//! enum with `as_str` and `parse` (CS-11). Values that cross the storage
//! boundary as text use exactly the strings of the contract (section 6 and 7).

use std::collections::BTreeSet;
use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::bot_template::{BotInstall, BotPreview};

#[cfg(test)]
mod test;

/// Time a plan stays applicable after `plan` returns it (contract 6.5).
pub const PLAN_TTL_MINUTES: i64 = 10;

/// Longest package id (contract 4.1, `extension_installs.package_id`).
pub const MAX_PACKAGE_ID_CHARS: usize = 128;

/// Longest version string.
pub const MAX_VERSION_CHARS: usize = 64;

/// Longest profile name.
pub const MAX_PROFILE_NAME_CHARS: usize = 120;

/// Longest package data key (contract 7, package storage API).
pub const MAX_DATA_KEY_CHARS: usize = 256;

/// Most changes one plan may carry.
pub const MAX_CHANGES_PER_PLAN: usize = 16;

macro_rules! uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// A new UUIDv7 id (CS-01).
            pub fn new_v7() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

uuid_id!(
    /// `extension_profiles.id`.
    ProfileId
);
uuid_id!(
    /// `extension_installs.id`. A reinstall of the same package gets a new one.
    InstallId
);
uuid_id!(
    /// `extension_operations.operation_id`. A plan and the apply of that plan
    /// share it (`planId` in the contract).
    OperationId
);
uuid_id!(
    /// `team.id`.
    TeamId
);

/// A Rox user id as the host established it (`"User".id`, for example
/// `macro|someone@example.com`). The inbound adapter builds it from
/// `RoxUserIdStr`; the domain only compares it. Never logged: it carries an
/// email.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(String);

impl UserId {
    /// Wrap an id the host already validated.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The stored string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for UserId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UserId(..)")
    }
}

/// A permanent package id `<publisher>.<name>`, for example `rox.team-tasks`.
/// Replace with `extension_manifest::PackageId` once that crate is frozen.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageId(String);

impl PackageId {
    /// Parse and check the id shape: lowercase segments joined by `.`, at least two.
    pub fn parse(raw: &str) -> Result<Self, ErrorCode> {
        let mut segments = raw.split('.');
        let first = segments.next().unwrap_or_default();
        let first_ok = !first.is_empty()
            && first
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        let mut rest = 0usize;
        let rest_ok = segments.all(|segment| {
            rest += 1;
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
        if raw.len() <= MAX_PACKAGE_ID_CHARS && first_ok && rest > 0 && rest_ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ErrorCode::InvalidInput)
        }
    }

    /// The id string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for PackageId {
    type Error = ErrorCode;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<PackageId> for String {
    fn from(value: PackageId) -> Self {
        value.0
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A release version string. Ordering of versions belongs to the catalog: the
/// lifecycle compares versions only for equality.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version(String);

impl Version {
    /// Parse a non-empty version of at most [`MAX_VERSION_CHARS`] characters.
    pub fn parse(raw: &str) -> Result<Self, ErrorCode> {
        if raw.is_empty() || raw.len() > MAX_VERSION_CHARS || raw.chars().any(char::is_whitespace) {
            Err(ErrorCode::InvalidInput)
        } else {
            Ok(Self(raw.to_owned()))
        }
    }

    /// The version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Version {
    type Error = ErrorCode;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<Version> for String {
    fn from(value: Version) -> Self {
        value.0
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A part id from the manifest (`^[a-z][a-z0-9-]{0,46}[a-z0-9]$`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PartId(String);

impl PartId {
    /// Parse a part id.
    pub fn parse(raw: &str) -> Result<Self, ErrorCode> {
        let bytes = raw.as_bytes();
        let ok = (2..=48).contains(&bytes.len())
            && bytes[0].is_ascii_lowercase()
            && bytes[bytes.len() - 1] != b'-'
            && bytes
                .iter()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-');
        if ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ErrorCode::InvalidInput)
        }
    }

    /// The part id string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for PartId {
    type Error = ErrorCode;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<PartId> for String {
    fn from(value: PartId) -> Self {
        value.0
    }
}

macro_rules! closed_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            /// Every value, in declaration order.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The contract string.
            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }

            /// Parse the contract string.
            pub fn parse(raw: &str) -> Option<Self> {
                match raw {
                    $($text => Some($name::$variant),)+
                    _ => None,
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = String::deserialize(deserializer)?;
                $name::parse(&raw).ok_or_else(|| {
                    serde::de::Error::custom(concat!("unknown ", stringify!($name)))
                })
            }
        }
    };
}

closed_enum!(
    /// The closed error list of contract 6.6. HTTP, SDK, agent tools, audit
    /// `result_code` and the i18n message `error_<code>` use the same string.
    ErrorCode {
        /// Manifest failed its schema.
        SchemaInvalid => "schema_invalid",
        /// Package id outside the publisher namespace.
        IdNamespaceMismatch => "id_namespace_mismatch",
        /// Compatibility range has no member.
        CompatRangeEmpty => "compat_range_empty",
        /// The host SDK is older than the release needs.
        SdkTooOld => "sdk_too_old",
        /// The host SDK is newer than the release allows.
        SdkTooNew => "sdk_too_new",
        /// Rox is older than the release needs.
        RoxTooOld => "rox_too_old",
        /// Rox is newer than the release allows.
        RoxTooNew => "rox_too_new",
        /// The release does not run on this platform.
        PlatformUnsupported => "platform_unsupported",
        /// A declared entry is missing from the build.
        EntryMissing => "entry_missing",
        /// A declared handler is missing from the build.
        HandlerMissing => "handler_missing",
        /// Two contributions share an id.
        RegistrationDuplicateId => "registration_duplicate_id",
        /// A request names a part the release does not declare.
        RegistrationUnknownPart => "registration_unknown_part",
        /// Reserved shared slot is taken.
        RegistrationSlotTaken => "registration_slot_taken",
        /// A chat card names an unknown tool.
        ChatCardUnknownTool => "chat_card_unknown_tool",
        /// Two packages declare the same tool name.
        ToolNameCollision => "tool_name_collision",
        /// A tool needs an undeclared capability.
        ToolRequiresUndeclared => "tool_requires_undeclared",
        /// Two settings share a key.
        SettingsDuplicateKey => "settings_duplicate_key",
        /// Settings migrations have a gap.
        MigrationsNotContiguous => "migrations_not_contiguous",
        /// A locale lacks a message.
        LocaleMissingMessage => "locale_missing_message",
        /// A capability name is not in the vocabulary.
        CapabilityUnknown => "capability_unknown",
        /// A capability is reserved and cannot be enabled.
        CapabilityUnavailable => "capability_unavailable",
        /// A dependency is not installed.
        DependencyMissing => "dependency_missing",
        /// A dependency version is out of range.
        DependencyVersionOutOfRange => "dependency_version_out_of_range",
        /// Dependencies form a cycle.
        DependencyCycle => "dependency_cycle",
        /// Two packages declare a conflict.
        ConflictDeclared => "conflict_declared",
        /// The catalog index is older than allowed.
        CatalogStale => "catalog_stale",
        /// The catalog index signature failed.
        CatalogUntrusted => "catalog_untrusted",
        /// No package with this id.
        UnknownPackage => "unknown_package",
        /// No release with this version.
        ReleaseUnknown => "release_unknown",
        /// The release is revoked.
        ReleaseRevoked => "release_revoked",
        /// The running build does not carry the release.
        ReleaseNotBundled => "release_not_bundled",
        /// Release bytes do not match the hash.
        IntegrityFailed => "integrity_failed",
        /// The caller may not do this.
        Forbidden => "forbidden",
        /// Missing or foreign object.
        NotFound => "not_found",
        /// Team policy refuses the change.
        PolicyDenied => "policy_denied",
        /// A program tried to consent.
        ProgramCannotConsent => "program_cannot_consent",
        /// No consent row matches the plan digest.
        ConsentMissing => "consent_missing",
        /// Profile revision or catalog sequence moved since the plan.
        PlanStale => "plan_stale",
        /// The plan is older than its time to live.
        PlanExpired => "plan_expired",
        /// The operation id was used with another body.
        IdempotencyKeyReused => "idempotency_key_reused",
        /// Another operation of the profile is running.
        OperationInProgress => "operation_in_progress",
        /// The operation passed the point where cancel is allowed.
        TooLate => "too_late",
        /// Other installs depend on this one.
        HasDependents => "has_dependents",
        /// The package is not installed in the profile.
        NotInstalled => "not_installed",
        /// Rollback has no target.
        NoPreviousVersion => "no_previous_version",
        /// The activation hook failed or timed out.
        ActivationFailed => "activation_failed",
        /// The host health check failed.
        HealthCheckFailed => "health_check_failed",
        /// Compensation failed.
        RestoreFailed => "restore_failed",
        /// The person has as many bots as they may.
        BotLimitReached => "bot_limit_reached",
        /// A request field is malformed.
        InvalidInput => "invalid_input",
        /// Call time: no grant.
        PermissionDenied => "permission_denied",
        /// Call time: the grant was revoked.
        PermissionRevoked => "permission_revoked",
        /// Call time: a quota is spent.
        QuotaExceeded => "quota_exceeded",
        /// Call time: the install is off.
        Deactivated => "deactivated",
        /// The turn or host-mediated call was cancelled.
        Cancelled => "cancelled",
        /// A host dependency failed.
        HostUnavailable => "host_unavailable",
        /// Lease: the resource is held.
        ResourceBusy => "resource_busy",
        /// Lease: instance ownership not provable.
        InstanceUnverifiable => "instance_unverifiable",
        /// Lease: the id is not the live lease.
        LeaseStale => "lease_stale",
        /// Lease: no executor answers.
        ExecutorUnavailable => "executor_unavailable",
        /// Web host: chunk failed to load.
        ChunkLoadFailed => "chunk_load_failed",
        /// Web host: activate threw.
        ActivateThrew => "activate_threw",
        /// Web host: activate timed out.
        ActivateTimeout => "activate_timeout",
        /// Web host: the module broke the contract.
        ContractViolation => "contract_violation",
        /// Web host: a handler threw.
        HandlerThrew => "handler_threw",
        /// Web host: render threw.
        RenderThrew => "render_threw",
        /// Web host: dispose threw.
        DisposeThrew => "dispose_threw",
    }
);

impl std::error::Error for ErrorCode {}

/// Agent tool results carry codes; their JSON Schema is the closed string list.
impl schemars::JsonSchema for ErrorCode {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ExtensionErrorCode".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let names: Vec<&str> = Self::ALL.iter().map(|code| code.as_str()).collect();
        schemars::json_schema!({ "type": "string", "enum": names })
    }
}

closed_enum!(
    /// Who owns a profile.
    ProfileKind {
        /// One user, an agent teammate included.
        Personal => "personal",
        /// One team; only `Admin` and `Owner` change it.
        Team => "team",
    }
);

/// The one owner of a profile (owner-XOR in `extension_profiles`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProfileOwner {
    /// A personal profile of this user.
    Personal {
        /// The owner.
        user_id: UserId,
    },
    /// A team profile.
    Team {
        /// The owning team.
        team_id: TeamId,
    },
}

impl ProfileOwner {
    /// The kind of profile this owner makes.
    pub fn kind(&self) -> ProfileKind {
        match self {
            ProfileOwner::Personal { .. } => ProfileKind::Personal,
            ProfileOwner::Team { .. } => ProfileKind::Team,
        }
    }
}

/// One profile row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Id.
    pub id: ProfileId,
    /// Owner.
    pub owner: ProfileOwner,
    /// Display name; the client localizes the default one.
    pub name: String,
    /// The profile an owner gets without creating one. One per owner.
    pub is_default: bool,
    /// Adds 1 on every committed operation. A plan records it; apply compares it.
    pub revision: u64,
    /// Creator.
    pub created_by: Option<UserId>,
}

/// What the caller may do with a profile. A missing or foreign profile is
/// [`ProfileAccess::None`] and surfaces as `not_found`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileAccess {
    /// Not visible.
    None,
    /// Read installs; no change.
    Read,
    /// Plan and apply changes.
    Manage,
}

closed_enum!(
    /// Durable install state (contract 6.3).
    InstallState {
        /// Reserved: this implementation never persists it (install is one transaction).
        Installing => "installing",
        /// Present in the profile.
        Installed => "installed",
        /// Compensation failed or the outcome is unknown; nothing is routed.
        NeedsAttention => "needs_attention",
        /// Reserved: this implementation never persists it (remove is one transaction).
        Removing => "removing",
        /// Tombstone.
        Removed => "removed",
    }
);

closed_enum!(
    /// What must restart before a committed change runs.
    RestartScope {
        /// The web client reloads.
        ClientReload => "client_reload",
        /// The agent session restarts.
        AgentSession => "agent_session",
        /// The computer restarts its runtime.
        Computer => "computer",
    }
);

/// One install row: the package is present in the profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Install {
    /// Id; new on every reinstall.
    pub id: InstallId,
    /// Profile.
    pub profile_id: ProfileId,
    /// Package.
    pub package_id: PackageId,
    /// Durable state.
    pub state: InstallState,
    /// Whole-package switch.
    pub enabled: bool,
    /// `None` means every part; otherwise only these parts are on.
    pub enabled_parts: Option<BTreeSet<PartId>>,
    /// The pinned release. Only its code is loaded and routed.
    pub active_version: Version,
    /// The release `rollback` returns to.
    pub previous_version: Option<Version>,
    /// Set when the committed change waits for a restart.
    pub restart_scope: Option<RestartScope>,
    /// Optimistic concurrency token of the row.
    pub revision: u64,
    /// Enable, disable, update, rollback, remove and part changes add 1.
    pub generation: u64,
    /// Owned by the broker: a grant revocation adds 1. Starts at 1.
    pub authority_epoch: u64,
    /// The user who installed it.
    pub created_by: Option<UserId>,
    /// Set together with [`InstallState::Removed`].
    pub removed_at: Option<DateTime<Utc>>,
}

impl Install {
    /// Whether `part` is on under this row.
    pub fn part_enabled(&self, part: &PartId) -> bool {
        self.enabled
            && self
                .enabled_parts
                .as_ref()
                .is_none_or(|parts| parts.contains(part))
    }
}

/// Settings of one install. Values marked secret in the manifest never reach
/// this row (contract 7 rule 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The JSON object, at most 64 KiB.
    pub value: serde_json::Value,
    /// Schema version of the release that wrote it.
    pub schema_version: u32,
    /// Adds 1 on every write.
    pub revision: u64,
}

/// Which partition of package data a row lives in (contract 7, tables 16 and 17).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "audience", rename_all = "snake_case")]
pub enum DataAudience {
    /// `extension_shared_data`.
    Shared,
    /// `extension_user_data` of this user.
    User {
        /// The user whose partition it is.
        user_id: UserId,
    },
}

/// One package data row, keyed by `(profile_id, package_id)` plus audience and key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataRow {
    /// Partition.
    pub audience: DataAudience,
    /// Package-chosen key.
    pub key: String,
    /// Value.
    pub value: serde_json::Value,
    /// Optimistic concurrency token.
    pub revision: u64,
}

/// The grant set of one install as the permission broker serializes it. The
/// lifecycle stores and hands it back unread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GrantSnapshot(pub serde_json::Value);

/// What `update` saves and `rollback` restores (`extension_install_snapshots`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallSnapshot {
    /// Id.
    pub id: Uuid,
    /// Install.
    pub install_id: InstallId,
    /// The update operation that wrote it.
    pub operation_id: OperationId,
    /// The version before the update.
    pub version: Version,
    /// Switch before the update.
    pub enabled: bool,
    /// Parts before the update.
    pub enabled_parts: Option<BTreeSet<PartId>>,
    /// Settings before the update.
    pub settings: Option<Settings>,
    /// `dataVersion` of the release before the update.
    pub data_version: u32,
    /// Grant set before the update.
    pub grants: GrantSnapshot,
    /// Whether the package data rows were copied to `extension_data_snapshots`.
    pub data_copied: bool,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// The catalog verdict on one release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Admission {
    /// Pinnable.
    Allowed,
    /// Revoked by the index.
    Revoked,
    /// The build does not carry it.
    NotBundled,
    /// A compatibility check refused it with this code.
    Incompatible(ErrorCode),
}

impl Admission {
    /// The refusal code, or `Ok` when pinnable.
    pub fn check(self) -> Result<(), ErrorCode> {
        match self {
            Admission::Allowed => Ok(()),
            Admission::Revoked => Err(ErrorCode::ReleaseRevoked),
            Admission::NotBundled => Err(ErrorCode::ReleaseNotBundled),
            Admission::Incompatible(code) => Err(code),
        }
    }
}

/// What the catalog knows about one release that the lifecycle needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFacts {
    /// Package.
    pub package_id: PackageId,
    /// Version.
    pub version: Version,
    /// Catalog verdict.
    pub admission: Admission,
    /// `dataVersion` of the manifest.
    pub data_version: u32,
    /// Settings schema version of the manifest.
    pub settings_schema_version: u32,
    /// Default settings object of the manifest.
    pub default_settings: serde_json::Value,
    /// Declared part ids.
    pub parts: BTreeSet<PartId>,
    /// Restart a switch to this release needs, if any.
    pub restart: Option<RestartScope>,
    /// Permissions the manifest requests. The broker turns the ones not yet granted into the plan's grants.
    #[serde(default)]
    pub requested_permissions: Vec<RequestedPermission>,
    /// When the signed index published this release.
    #[serde(default)]
    pub published_at: Option<DateTime<Utc>>,
    /// Content hash from the signed release metadata.
    #[serde(default)]
    pub content_hash: String,
    /// Revocation reason code or message key when `admission` is `Revoked`.
    #[serde(default)]
    pub revocation_reason: Option<String>,
}

/// One permission a release requests: a vocabulary name and the scope JSON of the authority module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestedPermission {
    /// Capability name, for example `tasks.read`.
    pub capability: String,
    /// Scope as `crate::domain::authority::capability::Scope` serializes it.
    pub scope: serde_json::Value,
}

closed_enum!(
    /// `Change.kind` (contract 6.5).
    ChangeKind {
        /// Add the package to the profile, disabled, pinned to the current release.
        Install => "install",
        /// Turn the package or listed parts on.
        Enable => "enable",
        /// Turn the package or listed parts off. Data, settings, grants stay.
        Disable => "disable",
        /// Pin the current release; the old one becomes previous.
        Update => "update",
        /// Pin the previous release and restore the snapshot.
        Rollback => "rollback",
        /// Write a tombstone; grants are revoked; data stays.
        Remove => "remove",
        /// Replace settings.
        Configure => "configure",
        /// Add capabilities; the consent of the plan writes the grants.
        Grant => "grant",
    }
);

/// One requested change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Kind.
    pub kind: ChangeKind,
    /// Package.
    pub package_id: PackageId,
    /// Requested version; only `install` and `update` read it, and only to
    /// check it equals the current release.
    pub version: Option<Version>,
    /// Parts for `enable` and `disable`; `None` is the whole package.
    pub parts: Option<BTreeSet<PartId>>,
    /// Capabilities for `grant`, as vocabulary names. The broker reads them.
    pub capabilities: Option<Vec<String>>,
    /// New settings for `configure`.
    pub settings: Option<serde_json::Value>,
    /// Seconds an `enable` lasts before it turns back; at most [`MAX_TEMPORARY_ENABLE_SECS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    /// For the `install` of a bot template: the person's language and time zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotInstall>,
}

/// Ceiling of [`Change::ttl`]: one hour, the lease ceiling.
pub const MAX_TEMPORARY_ENABLE_SECS: u32 = 3600;

closed_enum!(
    /// Consequence codes shown in the plan (contract 6.5 `removalConsequences`).
    Consequence {
        /// Registrations and listeners go away.
        ListenersRemoved => "listeners_removed",
        /// Package data stays.
        DataKept => "data_kept",
        /// Package data returns to the snapshot of the last update.
        DataReverted => "data_reverted",
        /// Settings stay.
        SettingsKept => "settings_kept",
        /// Grants of the install are revoked.
        GrantsRevoked => "grants_revoked",
        /// Settings return to the snapshot of the last update.
        SettingsReverted => "settings_reverted",
    }
);

/// One resolved step of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedStep {
    /// Kind.
    pub kind: ChangeKind,
    /// Package.
    pub package_id: PackageId,
    /// Pinned version before.
    pub from_version: Option<Version>,
    /// Pinned version after.
    pub to_version: Option<Version>,
    /// `false` when the state already equals the request.
    pub changes_state: bool,
    /// Consequences shown to the person.
    pub consequences: Vec<Consequence>,
    /// Restart the step needs.
    pub restart: Option<RestartScope>,
}

/// A refusal found while planning; `apply` refuses with the first one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    /// Code.
    pub code: ErrorCode,
    /// Package.
    pub package_id: PackageId,
}

/// The effect section of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEffect {
    /// Kind of the target profile.
    pub profile_kind: ProfileKind,
    /// Steps in request order.
    pub steps: Vec<PlannedStep>,
    /// Permission diff per change as the broker computed it (opaque here).
    pub permission_diff: Vec<serde_json::Value>,
    /// Refusals; empty means apply may run.
    pub blocked_by: Vec<Blocked>,
    /// The bot apply creates, when the plan installs a bot template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotPreview>,
}

closed_enum!(
    /// Whether apply needs a consent row for the digest.
    ConsentNeed {
        /// No consent.
        NotRequired => "not_required",
        /// A person must consent to the digest first.
        Required => "required",
    }
);

/// Hex SHA-256 of the canonical plan body.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlanDigest(String);

impl PlanDigest {
    /// Wrap a digest the caller sent; compared, never trusted.
    pub fn from_hex(hex: impl Into<String>) -> Self {
        Self(hex.into())
    }

    /// The hex string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The fields a digest covers, in a fixed order.
#[derive(Serialize)]
struct DigestBody<'a> {
    plan_id: OperationId,
    profile_id: ProfileId,
    profile_revision: u64,
    catalog_sequence: u64,
    changes: &'a [Change],
    effect: &'a PlanEffect,
    consent: ConsentNeed,
    expires_at: DateTime<Utc>,
}

/// A stored description of a requested change. It changes no profile row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Id of the operation row; `apply` takes it.
    pub plan_id: OperationId,
    /// Digest of everything below.
    pub digest: PlanDigest,
    /// Target profile.
    pub profile_id: ProfileId,
    /// Profile revision the plan was computed at.
    pub profile_revision: u64,
    /// Catalog sequence the plan was computed at.
    pub catalog_sequence: u64,
    /// Requested changes.
    pub changes: Vec<Change>,
    /// Effects.
    pub effect: PlanEffect,
    /// Consent need.
    pub consent: ConsentNeed,
    /// Apply refuses with `plan_expired` after this.
    pub expires_at: DateTime<Utc>,
}

impl Plan {
    /// Build a plan and compute its digest.
    #[expect(
        clippy::too_many_arguments,
        reason = "each argument is one covered field of the digest; a builder only moves the list"
    )]
    pub fn new(
        plan_id: OperationId,
        profile_id: ProfileId,
        profile_revision: u64,
        catalog_sequence: u64,
        changes: Vec<Change>,
        effect: PlanEffect,
        consent: ConsentNeed,
        expires_at: DateTime<Utc>,
    ) -> Self {
        let digest = Self::compute_digest(
            plan_id,
            profile_id,
            profile_revision,
            catalog_sequence,
            &changes,
            &effect,
            consent,
            expires_at,
        );
        Self {
            plan_id,
            digest,
            profile_id,
            profile_revision,
            catalog_sequence,
            changes,
            effect,
            consent,
            expires_at,
        }
    }

    /// Recompute the digest of the stored fields.
    pub fn recompute_digest(&self) -> PlanDigest {
        Self::compute_digest(
            self.plan_id,
            self.profile_id,
            self.profile_revision,
            self.catalog_sequence,
            &self.changes,
            &self.effect,
            self.consent,
            self.expires_at,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the covered fields one to one"
    )]
    fn compute_digest(
        plan_id: OperationId,
        profile_id: ProfileId,
        profile_revision: u64,
        catalog_sequence: u64,
        changes: &[Change],
        effect: &PlanEffect,
        consent: ConsentNeed,
        expires_at: DateTime<Utc>,
    ) -> PlanDigest {
        let body = DigestBody {
            plan_id,
            profile_id,
            profile_revision,
            catalog_sequence,
            changes,
            effect,
            consent,
            expires_at,
        };
        // Canonicalize every JSON value (recursively sorting object keys) so the digest is invariant under
        // Postgres JSONB round-trips even when `serde_json/preserve_order` is active in the workspace.
        let value = serde_json::to_value(&body).unwrap_or(serde_json::Value::Null);
        let canonical = canonicalize_json(&value);
        let bytes = serde_json::to_vec(&canonical).unwrap_or_default();
        let hash = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(64);
        for byte in hash.iter() {
            use std::fmt::Write as _;
            let _ = write!(hex, "{byte:02x}");
        }
        PlanDigest(hex)
    }
}

/// Canonical JSON wrapper whose objects serialize keys in sorted `BTreeMap` order.
#[derive(Serialize)]
#[serde(untagged)]
enum CanonicalJson<'a> {
    Null,
    Bool(bool),
    Number(&'a serde_json::Number),
    String(&'a str),
    Array(Vec<CanonicalJson<'a>>),
    Object(std::collections::BTreeMap<&'a str, CanonicalJson<'a>>),
}

/// Serialize a JSON value with object keys sorted recursively so equality and digests are invariant under
/// Postgres `JSONB` key reordering even when `serde_json/preserve_order` is enabled.
#[must_use]
pub fn canonical_json_string(value: &serde_json::Value) -> String {
    serde_json::to_string(&canonicalize_json(value)).unwrap_or_default()
}

fn canonicalize_json(value: &serde_json::Value) -> CanonicalJson<'_> {
    match value {
        serde_json::Value::Null => CanonicalJson::Null,
        serde_json::Value::Bool(b) => CanonicalJson::Bool(*b),
        serde_json::Value::Number(n) => CanonicalJson::Number(n),
        serde_json::Value::String(s) => CanonicalJson::String(s),
        serde_json::Value::Array(items) => {
            CanonicalJson::Array(items.iter().map(canonicalize_json).collect())
        }
        serde_json::Value::Object(map) => CanonicalJson::Object(
            map.iter()
                .map(|(k, v)| (k.as_str(), canonicalize_json(v)))
                .collect(),
        ),
    }
}

closed_enum!(
    /// Durable phase of an operation row. The finer phases of contract 6.4
    /// (`snapshotted` to `health_checked`) run inside one database transaction
    /// here and are never stored; see `AGENTS.md`.
    OperationPhase {
        /// Stored plan; apply may run.
        Planned => "planned",
        /// Apply claimed it; its transaction is open or was lost.
        Confirmed => "confirmed",
        /// Applied.
        Committed => "committed",
        /// Refused before any change; nothing changed.
        Refused => "refused",
        /// Failed after the claim; the transaction rolled back, nothing changed.
        Restored => "restored",
        /// Compensation failed; the install needs attention.
        RestoreFailed => "restore_failed",
        /// Cancelled before the claim.
        Cancelled => "cancelled",
    }
);

impl OperationPhase {
    /// Whether apply returns the stored outcome instead of running.
    pub fn is_terminal(self) -> bool {
        !matches!(self, OperationPhase::Planned | OperationPhase::Confirmed)
    }
}

closed_enum!(
    /// `ApplyOutcome.application` (contract 6.5).
    Application {
        /// Committed and running.
        Applied => "applied",
        /// Committed; runs after a restart of `restart_scope`.
        RestartPending => "restart_pending",
        /// A program asked; a person must consent through the review path.
        ConfirmationRequired => "confirmation_required",
        /// Refused with a code; nothing changed.
        Refused => "refused",
        /// Failed with a code; `restored` says whether the old state holds.
        Failed => "failed",
        /// Cancelled.
        Cancelled => "cancelled",
        /// The outcome is unknown until reconciled.
        Unknown => "unknown",
    }
);

/// The result of `apply` and `cancel`. Stored on the operation row; a repeat
/// returns it unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyOutcome {
    /// Operation.
    pub operation_id: OperationId,
    /// Application status.
    pub application: Application,
    /// Whether any profile row changed.
    pub changed: bool,
    /// Refusal or failure code.
    pub code: Option<ErrorCode>,
    /// For `failed`: whether the state before the operation holds.
    pub restored: Option<bool>,
    /// For `restart_pending`.
    pub restart_scope: Option<RestartScope>,
    /// For `confirmation_required`: the review a person answers in the app.
    pub review_id: Option<Uuid>,
    /// Installs the operation touched.
    pub installs: Vec<InstallId>,
    /// The bot the operation created, or the one the person already had from the template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Uuid>,
}

impl ApplyOutcome {
    /// A refusal that changed nothing.
    pub fn refused(operation_id: OperationId, code: ErrorCode) -> Self {
        Self {
            operation_id,
            application: Application::Refused,
            changed: false,
            code: Some(code),
            restored: None,
            restart_scope: None,
            review_id: None,
            installs: Vec::new(),
            bot_id: None,
        }
    }
}

/// One operation row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    /// Id (= plan id).
    pub id: OperationId,
    /// Target profile.
    pub profile_id: ProfileId,
    /// The person or program that planned it; only they apply or cancel it.
    pub user_id: UserId,
    /// Ties the plan, the apply and the audit rows together.
    pub correlation_id: Uuid,
    /// Phase.
    pub phase: OperationPhase,
    /// The plan.
    pub plan: Plan,
    /// Stored result once terminal.
    pub outcome: Option<ApplyOutcome>,
    /// When apply claimed it.
    pub claimed_at: Option<DateTime<Utc>>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
    /// When it became terminal.
    pub settled_at: Option<DateTime<Utc>>,
}

closed_enum!(
    /// Who is acting. A program is an agent run, a bot or a runtime
    /// (`rox_authorization::is_program_run`).
    ActorKind {
        /// A person in a signed-in session.
        Person => "person",
        /// A program.
        Program => "program",
    }
);

/// The acting principal, established by the host from the credential.
/// No request field fills it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    /// The user.
    pub user_id: UserId,
    /// Person or program.
    pub kind: ActorKind,
    /// Correlation id of the request.
    pub correlation_id: Uuid,
}

closed_enum!(
    /// Audit actions the lifecycle writes (subset of contract 8.5).
    AuditAction {
        /// Install.
        Install => "install",
        /// Configure.
        Configure => "configure",
        /// Enable.
        Enable => "enable",
        /// Disable.
        Disable => "disable",
        /// Update.
        Update => "update",
        /// Rollback.
        Rollback => "rollback",
        /// Remove.
        Remove => "remove",
        /// Grant.
        Grant => "grant",
        /// Error after a claim.
        Error => "error",
        /// Policy decision refused a change.
        PolicyDecision => "policy_decision",
        /// Profile created.
        ProfileCreate => "profile_create",
        /// Package data of `(profile_id, package_id)` deleted.
        DeleteData => "delete_data",
        /// A temporary enable ran out and turned back.
        Expire => "expire",
    }
);

impl From<ChangeKind> for AuditAction {
    fn from(kind: ChangeKind) -> Self {
        match kind {
            ChangeKind::Install => AuditAction::Install,
            ChangeKind::Enable => AuditAction::Enable,
            ChangeKind::Disable => AuditAction::Disable,
            ChangeKind::Update => AuditAction::Update,
            ChangeKind::Rollback => AuditAction::Rollback,
            ChangeKind::Remove => AuditAction::Remove,
            ChangeKind::Configure => AuditAction::Configure,
            ChangeKind::Grant => AuditAction::Grant,
        }
    }
}

closed_enum!(
    /// Audit decision column.
    AuditDecision {
        /// Allowed.
        Allow => "allow",
        /// Denied.
        Deny => "deny",
    }
);

/// `result_code` of a successful management row.
pub const RESULT_OK: &str = "ok";

/// `result_code` of a request that equalled the current state.
pub const RESULT_UNCHANGED: &str = "unchanged";

/// One audit entry. Ids, codes and versions only: never settings values, data
/// values or tokens (contract 8.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// Correlation id.
    pub correlation_id: Uuid,
    /// Operation.
    pub operation_id: Option<OperationId>,
    /// Acting user.
    pub actor_id: UserId,
    /// Person or program.
    pub actor_kind: ActorKind,
    /// Team of a team profile.
    pub team_id: Option<TeamId>,
    /// Profile.
    pub profile_id: Option<ProfileId>,
    /// Install.
    pub install_id: Option<InstallId>,
    /// Package.
    pub package_id: Option<PackageId>,
    /// Version after the change.
    pub version: Option<Version>,
    /// Action.
    pub action: AuditAction,
    /// Decision.
    pub decision: Option<AuditDecision>,
    /// [`RESULT_OK`], [`RESULT_UNCHANGED`] or an [`ErrorCode`] string.
    pub result_code: String,
}

/// A port failure: storage, network or a dependency. Never a refusal.
#[derive(Debug, thiserror::Error)]
#[error("port failure: {0}")]
pub struct PortError(#[source] pub Box<dyn std::error::Error + Send + Sync + 'static>);

impl PortError {
    /// Wrap any error.
    pub fn new(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self(Box::new(error))
    }
}

/// Errors of the lifecycle service.
#[derive(Debug, thiserror::Error)]
pub enum LifecycleError {
    /// A refusal from the closed list; nothing changed.
    #[error("refused: {0}")]
    Refused(ErrorCode),
    /// A port failed; the transaction rolled back.
    #[error(transparent)]
    Port(#[from] PortError),
}

impl LifecycleError {
    /// The contract code: the refusal, or `host_unavailable` for a port failure.
    pub fn code(&self) -> ErrorCode {
        match self {
            LifecycleError::Refused(code) => *code,
            LifecycleError::Port(_) => ErrorCode::HostUnavailable,
        }
    }
}

impl From<ErrorCode> for LifecycleError {
    fn from(code: ErrorCode) -> Self {
        LifecycleError::Refused(code)
    }
}

/// Rows `delete_data` removed, by class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedRows {
    /// `extension_shared_data` rows.
    pub shared: u64,
    /// `extension_user_data` rows.
    pub user: u64,
    /// `extension_data_snapshots` and `extension_install_snapshots` rows of the package's installs.
    pub snapshot: u64,
}

/// What `delete_data` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRemoval {
    /// Id of the audit rows of this removal.
    pub operation_id: OperationId,
    /// The live install that was removed first, if there was one.
    pub removed_install: Option<InstallId>,
    /// Rows deleted.
    pub rows: DeletedRows,
}

/// An install with its settings, as `list` returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallView {
    /// Row.
    pub install: Install,
    /// Settings, if written.
    pub settings: Option<Settings>,
}

/// A profile and its live installs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileView {
    /// Profile.
    pub profile: Profile,
    /// Live installs, by package id.
    pub installs: Vec<InstallView>,
}

/// Machine names and effect classes of the eleven extension management tools.
pub const MANAGEMENT_TOOLS: [(&str, ai_toolset::ToolKind); 11] = [
    ("SearchExtensions", ai_toolset::ToolKind::ReadOnly),
    ("ReadExtension", ai_toolset::ToolKind::ReadOnly),
    ("ListProfileExtensions", ai_toolset::ToolKind::ReadOnly),
    ("ReadExtensionHealth", ai_toolset::ToolKind::ReadOnly),
    ("ReadExtensionSurfaces", ai_toolset::ToolKind::ReadOnly),
    ("PlanExtensionChange", ai_toolset::ToolKind::Additive),
    ("ApplyExtensionChange", ai_toolset::ToolKind::Destructive),
    (
        "RevokeExtensionPermissions",
        ai_toolset::ToolKind::Destructive,
    ),
    ("DeleteExtensionData", ai_toolset::ToolKind::Destructive),
    ("SetExtensionSafeMode", ai_toolset::ToolKind::Destructive),
    ("DraftExtension", ai_toolset::ToolKind::Additive),
];
