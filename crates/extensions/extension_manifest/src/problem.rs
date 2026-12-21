//! What a check found wrong. A code is stable: HTTP, the SDK, agent tools,
//! audit `result_code` and the message name `error_<code>` use the same one.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fmt;

/// One code of the "Manifest and set" group, in the order of validation.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    Type,
)]
#[serde(rename_all = "snake_case")]
pub enum ProblemCode {
    // 1. Decode.
    SchemaInvalid,
    IdNamespaceMismatch,
    CompatRangeEmpty,
    // 2. Host fit.
    SdkTooOld,
    SdkTooNew,
    RoxTooOld,
    RoxTooNew,
    PlatformUnsupported,
    // 3. Entry and handlers.
    EntryMissing,
    HandlerMissing,
    // 4. Registrations.
    RegistrationDuplicateId,
    RegistrationUnknownPart,
    ChatCardUnknownTool,
    // 5. Data and text.
    SettingsDuplicateKey,
    MigrationsNotContiguous,
    LocaleMissingMessage,
    // 6. Capabilities.
    CapabilityUnknown,
    CapabilityUnavailable,
    ToolRequiresUndeclared,
    // 7. Set rules.
    DependencyMissing,
    DependencyVersionOutOfRange,
    DependencyCycle,
    ConflictDeclared,
    RegistrationSlotTaken,
    ToolNameCollision,
}

impl ProblemCode {
    /// Every code, in validation order.
    pub const ALL: [ProblemCode; 25] = [
        Self::SchemaInvalid,
        Self::IdNamespaceMismatch,
        Self::CompatRangeEmpty,
        Self::SdkTooOld,
        Self::SdkTooNew,
        Self::RoxTooOld,
        Self::RoxTooNew,
        Self::PlatformUnsupported,
        Self::EntryMissing,
        Self::HandlerMissing,
        Self::RegistrationDuplicateId,
        Self::RegistrationUnknownPart,
        Self::ChatCardUnknownTool,
        Self::SettingsDuplicateKey,
        Self::MigrationsNotContiguous,
        Self::LocaleMissingMessage,
        Self::CapabilityUnknown,
        Self::CapabilityUnavailable,
        Self::ToolRequiresUndeclared,
        Self::DependencyMissing,
        Self::DependencyVersionOutOfRange,
        Self::DependencyCycle,
        Self::ConflictDeclared,
        Self::RegistrationSlotTaken,
        Self::ToolNameCollision,
    ];

    /// The wire form, such as `sdk_too_new`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SchemaInvalid => "schema_invalid",
            Self::IdNamespaceMismatch => "id_namespace_mismatch",
            Self::CompatRangeEmpty => "compat_range_empty",
            Self::SdkTooOld => "sdk_too_old",
            Self::SdkTooNew => "sdk_too_new",
            Self::RoxTooOld => "rox_too_old",
            Self::RoxTooNew => "rox_too_new",
            Self::PlatformUnsupported => "platform_unsupported",
            Self::EntryMissing => "entry_missing",
            Self::HandlerMissing => "handler_missing",
            Self::RegistrationDuplicateId => "registration_duplicate_id",
            Self::RegistrationUnknownPart => "registration_unknown_part",
            Self::ChatCardUnknownTool => "chat_card_unknown_tool",
            Self::SettingsDuplicateKey => "settings_duplicate_key",
            Self::MigrationsNotContiguous => "migrations_not_contiguous",
            Self::LocaleMissingMessage => "locale_missing_message",
            Self::CapabilityUnknown => "capability_unknown",
            Self::CapabilityUnavailable => "capability_unavailable",
            Self::ToolRequiresUndeclared => "tool_requires_undeclared",
            Self::DependencyMissing => "dependency_missing",
            Self::DependencyVersionOutOfRange => "dependency_version_out_of_range",
            Self::DependencyCycle => "dependency_cycle",
            Self::ConflictDeclared => "conflict_declared",
            Self::RegistrationSlotTaken => "registration_slot_taken",
            Self::ToolNameCollision => "tool_name_collision",
        }
    }
}

impl fmt::Display for ProblemCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One failed check: its code, where it is and what belongs there. `place`
/// and `detail` name manifest positions, ids and versions, never free text
/// the manifest holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub struct Problem {
    pub code: ProblemCode,
    /// A path such as `contributions[2].handler`, or `manifest`.
    pub place: String,
    pub detail: String,
}

impl Problem {
    pub(crate) fn new(
        code: ProblemCode,
        place: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            place: place.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} {}", self.code, self.place, self.detail)
    }
}
