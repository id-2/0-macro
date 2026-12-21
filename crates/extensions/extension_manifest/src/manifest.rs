//! `rox-extension.json`. Unknown members are rejected at every level, field
//! names are camelCase, and the manifest never holds display text: every
//! `...Key` names a message of the package namespace.

use crate::bot_template::BotTemplate;
use crate::capability::{Capability, PermissionRequest};
use crate::contribution::{Contribution, JsonObject};
use crate::ids::{
    CategoryId, CommitId, HandlerName, HostFeature, IconName, LocalId, LocaleTag, McpToolName,
    MessageKey, Namespace, PackageId, PublisherId, RelativePath, RepositoryUrl, SpdxExpression,
};
use crate::version::{RoxRange, SemVer, SemVerRange};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// The manifest of one release of a package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(title = "RoxExtensionManifest")]
pub struct ExtensionManifest {
    pub manifest_version: ManifestVersion,
    pub id: PackageId,
    pub publisher: Publisher,
    /// The pair `(id, version)` is immutable: a changed file needs a new version.
    pub version: SemVer,
    pub display: Display,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Listing)]
    pub listing: Option<Listing>,
    pub compatibility: Compatibility,
    pub platforms: Vec<Platform>,
    pub locales: Locales,
    pub execution: Execution,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Activation)]
    pub activation: Option<Activation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub parts: Vec<Part>,
    pub contributions: Vec<Contribution>,
    pub permissions: Vec<PermissionRequest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub dependencies: Vec<Dependency>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub conflicts: Vec<Conflict>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub settings: Vec<Setting>,
    /// Equals the number of migrations.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[specta(optional)]
    pub data_version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub migrations: Vec<Migration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Limits)]
    pub limits: Option<Limits>,
    /// Remote MCP tool allow-lists (contract section 20). Tools outside `readTools`
    /// and `writeTools` are refused before any byte leaves the host.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub remote_mcp: Vec<RemoteMcpPolicy>,
    /// Makes the release a bot template: installing it creates a bot of the
    /// person's own instead of adding a package to a profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = BotTemplate)]
    pub bot_template: Option<BotTemplate>,
    pub license: SpdxExpression,
    pub source: Source,
}

/// Exact-name allow-list for one remote MCP server connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RemoteMcpPolicy {
    pub connection: LocalId,
    pub read_tools: Vec<McpToolName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub write_tools: Vec<McpToolName>,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// The manifest format. v0.2 accepts both `"0.1"` and `"0.2"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
pub enum ManifestVersion {
    #[serde(rename = "0.1")]
    V0_1,
    #[serde(rename = "0.2")]
    V0_2,
}

/// Who publishes the package. `id` equals the part of the package id before the dot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Publisher {
    pub id: PublisherId,
    /// The publisher's legal or trade name, 1 to 80 characters.
    pub name: String,
}

/// What the catalog card shows, as message names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Display {
    pub name_key: MessageKey,
    pub summary_key: MessageKey,
    pub description_key: MessageKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = MessageKey)]
    pub help_key: Option<MessageKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = IconName)]
    pub icon: Option<IconName>,
    /// At most 4.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub categories: Vec<CategoryId>,
}

/// Catalog listing text. Optional in v0.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Listing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = MessageKey)]
    pub task_key: Option<MessageKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = MessageKey)]
    pub example_key: Option<MessageKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub capability_keys: Vec<MessageKey>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub keyword_keys: Vec<MessageKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = FirstRun)]
    pub first_run: Option<FirstRun>,
}

/// The first thing to try: exactly one of a command or a panel of this package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FirstRun {
    pub label_key: MessageKey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = LocalId)]
    pub command: Option<LocalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = LocalId)]
    pub panel: Option<LocalId>,
}

/// The Rox and SDK versions the release runs on. Both bounds are mandatory.
/// The manifest format and the host features are checked apart from `sdk`,
/// so a new host feature does not move the SDK out of existing ranges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Compatibility {
    pub rox: RoxRange,
    pub sdk: SemVerRange,
    /// The manifest format, at least 1. Absent means 1. A host refuses a
    /// format newer than the one it reads with `schema_invalid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    #[schemars(range(min = 1))]
    pub manifest_format: Option<u32>,
    /// Host features the release needs, such as `documentProvider`. A host
    /// that lacks one refuses the release with `capability_unavailable`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub requires: Vec<HostFeature>,
}

/// A platform the release supports.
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
#[serde(rename_all = "camelCase")]
pub enum Platform {
    Web,
    Desktop,
    Ios,
    Android,
}

/// The package's message namespace and languages. `supported` holds `en` and `ru`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Locales {
    pub namespace: Namespace,
    pub supported: Vec<LocaleTag>,
}

/// How the release runs. A `declarative` package carries only views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Execution {
    /// Code built into the Rox build: a web module, a server module, or both.
    Bundled {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        web: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        server: bool,
    },
    Declarative {},
}

/// Load the web module at enable time instead of on first use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Activation {
    pub mode: ActivationMode,
    pub reason_key: MessageKey,
}

/// When the web module loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "kebab-case")]
pub enum ActivationMode {
    OnEnabled,
}

/// A group of contributions a profile enables separately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Part {
    pub id: LocalId,
    pub title_key: MessageKey,
    pub enabled_by_default: bool,
}

/// Another package this one needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Dependency {
    pub id: PackageId,
    pub version: SemVerRange,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[specta(optional)]
    pub optional: bool,
}

/// A package that cannot be enabled beside this one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Conflict {
    pub id: PackageId,
    pub reason_key: MessageKey,
}

/// One install setting. The host renders the first four types as a form; a
/// `json` setting needs a `settingsPage` contribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Setting {
    #[serde(rename_all = "camelCase")]
    Boolean {
        key: LocalId,
        label_key: MessageKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = MessageKey)]
        description_key: Option<MessageKey>,
        default: bool,
    },
    #[serde(rename_all = "camelCase")]
    String {
        key: LocalId,
        label_key: MessageKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = MessageKey)]
        description_key: Option<MessageKey>,
        /// At most 2000.
        max_length: u32,
        default: String,
    },
    #[serde(rename_all = "camelCase")]
    Number {
        key: LocalId,
        label_key: MessageKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = MessageKey)]
        description_key: Option<MessageKey>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = f64)]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = f64)]
        max: Option<f64>,
        default: f64,
    },
    #[serde(rename_all = "camelCase")]
    Enum {
        key: LocalId,
        label_key: MessageKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = MessageKey)]
        description_key: Option<MessageKey>,
        /// At least 2.
        options: Vec<EnumOption>,
        default: LocalId,
    },
    #[serde(rename_all = "camelCase")]
    Json {
        key: LocalId,
        label_key: MessageKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = MessageKey)]
        description_key: Option<MessageKey>,
        /// The JSON Schema the service checks the value against.
        #[specta(type = specta_typescript::Unknown)]
        schema: JsonObject,
        #[specta(type = specta_typescript::Unknown)]
        default: serde_json::Value,
    },
}

/// One choice of an `enum` setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct EnumOption {
    pub value: LocalId,
    pub label_key: MessageKey,
}

/// One step of the package data format: from `toDataVersion - 1` to `toDataVersion`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Migration {
    pub to_data_version: u32,
    pub handler: HandlerName,
}

/// Limits that lower a host default. None may raise one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Limits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub calls_per_minute: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub storage_bytes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub event_handler_timeout_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub background_task_timeout_ms: Option<u32>,
    /// Maximum `model.complete` calls per backgroundTask or agentTool run (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub model_calls_per_run: Option<u32>,
    /// Maximum bytes returned by one `model.complete` call (default 65536).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub model_response_bytes: Option<u32>,
}

/// Host defaults, the upper bound of every limit. Proposed constants.
pub mod host_limits {
    pub const CALLS_PER_MINUTE: u32 = 600;
    pub const STORAGE_BYTES: u32 = 10 * 1024 * 1024;
    pub const EVENT_HANDLER_TIMEOUT_MS: u32 = 10_000;
    pub const BACKGROUND_TASK_TIMEOUT_MS: u32 = 120_000;
    pub const TOOL_TIMEOUT_MS: u32 = 30_000;
    pub const TOOL_MAX_RESULT_BYTES: u32 = 65_536;
    pub const VALUE_BYTES: u32 = 256 * 1024;
    pub const KEY_LENGTH: u32 = 256;
    pub const SETTINGS_BYTES: u32 = 64 * 1024;
    pub const STRING_SETTING_LENGTH: u32 = 2000;
    pub const AGENT_TOOL_DESCRIPTION_LENGTH: usize = 1024;
    pub const MODEL_CALLS_PER_RUN: u32 = 1;
    pub const MODEL_RESPONSE_BYTES: u32 = 65_536;
}

/// Where the code comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Source {
    pub kind: SourceKind,
    /// Required for `adaptation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = Upstream)]
    pub upstream: Option<Upstream>,
}

/// How the code relates to other work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    Original,
    Adaptation,
    CleanRoom,
}

/// The upstream an adaptation comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Upstream {
    pub repository: RepositoryUrl,
    pub commit: CommitId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = RelativePath)]
    pub path: Option<RelativePath>,
    pub license: SpdxExpression,
}

impl Setting {
    /// The setting key.
    pub fn key(&self) -> &LocalId {
        match self {
            Self::Boolean { key, .. }
            | Self::String { key, .. }
            | Self::Number { key, .. }
            | Self::Enum { key, .. }
            | Self::Json { key, .. } => key,
        }
    }

    fn message_keys(&self) -> Vec<&MessageKey> {
        let (label, description, options) = match self {
            Self::Boolean {
                label_key,
                description_key,
                ..
            }
            | Self::String {
                label_key,
                description_key,
                ..
            }
            | Self::Number {
                label_key,
                description_key,
                ..
            }
            | Self::Json {
                label_key,
                description_key,
                ..
            } => (label_key, description_key, &[][..]),
            Self::Enum {
                label_key,
                description_key,
                options,
                ..
            } => (label_key, description_key, options.as_slice()),
        };
        std::iter::once(label)
            .chain(description)
            .chain(options.iter().map(|option| &option.label_key))
            .collect()
    }
}

impl ExtensionManifest {
    /// This package's agent tools.
    pub fn agent_tools(&self) -> impl Iterator<Item = crate::contribution::AgentToolRef<'_>> {
        self.contributions
            .iter()
            .filter_map(Contribution::as_agent_tool)
    }

    /// Every message name the manifest references, sorted, without repeats.
    pub fn message_keys(&self) -> Vec<&MessageKey> {
        let display = &self.display;
        let mut keys: Vec<&MessageKey> = vec![
            &display.name_key,
            &display.summary_key,
            &display.description_key,
        ];
        keys.extend(&display.help_key);
        if let Some(listing) = &self.listing {
            keys.extend(&listing.task_key);
            keys.extend(&listing.example_key);
            keys.extend(&listing.capability_keys);
            keys.extend(&listing.keyword_keys);
            keys.extend(listing.first_run.as_ref().map(|first| &first.label_key));
        }
        keys.extend(
            self.activation
                .as_ref()
                .map(|activation| &activation.reason_key),
        );
        keys.extend(self.parts.iter().map(|part| &part.title_key));
        keys.extend(
            self.contributions
                .iter()
                .flat_map(Contribution::message_keys),
        );
        keys.extend(
            self.permissions
                .iter()
                .map(|permission| &permission.reason_key),
        );
        keys.extend(self.conflicts.iter().map(|conflict| &conflict.reason_key));
        keys.extend(self.settings.iter().flat_map(Setting::message_keys));
        keys.sort();
        keys.dedup();
        keys
    }

    /// Capabilities the package cannot run without.
    pub fn required_capabilities(&self) -> impl Iterator<Item = Capability> + '_ {
        self.permissions
            .iter()
            .filter(|permission| !permission.optional)
            .map(|permission| permission.capability)
    }

    /// Handler names a module of the given side must export: contributions
    /// that run there and, on the server, the migrations.
    pub fn handlers_on(&self, side: crate::contribution::RunsOn) -> Vec<&HandlerName> {
        use crate::contribution::RunsOn;
        let mut names: Vec<&HandlerName> = self
            .contributions
            .iter()
            .filter(|contribution| contribution.runs_on() == side)
            .filter_map(Contribution::handler)
            .collect();
        if side == RunsOn::Server {
            names.extend(self.migrations.iter().map(|migration| &migration.handler));
        }
        names.sort();
        names.dedup();
        names
    }
}
