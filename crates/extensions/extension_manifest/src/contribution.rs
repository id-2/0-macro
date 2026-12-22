//! Extension point kinds (9 v0.1 + 5 v0.2 + 3 agent context + theme +
//! document provider = 20). A contribution is data;
//! its code loads on activation, and the host registers it from this
//! declaration alone.
//!
//! The variants are struct variants, not newtype variants: specta-serde
//! 0.0.12 exports an internally tagged newtype variant as an externally
//! tagged one.

use crate::capability::Capability;
use crate::ids::{
    CssTokenName, DocumentFileType, EventName, HandlerName, IconName, LocalId, MessageKey,
    PackageId,
};
use crate::manifest::Platform;
use crate::surface::{SlotId, SlotMode, TransformOp, TransformTarget, read_capability};
use dynamic_ui::View;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use specta::Type;
use std::collections::BTreeMap;

/// A JSON Schema document carried in the manifest (a tool's input, a card's
/// answer, a `json` setting). The service checks values against it.
pub type JsonObject = serde_json::Map<String, serde_json::Value>;

/// One declared extension point entry, addressed as `<package id>/<id>`.
/// `part` names the part that enables it; without one it is on while the
/// package is enabled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Contribution {
    /// A Solid component (`handler`) or a server-decoded view (`view`) in a
    /// rail entry, a split pane or an object's side panel.
    #[serde(rename_all = "camelCase")]
    Panel {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        placement: PanelPlacement,
        /// Required for `side-panel`: the objects whose side panel shows it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        object_types: Vec<ObjectType>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = IconName)]
        icon: Option<IconName>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = HandlerName)]
        handler: Option<HandlerName>,
        /// A dynamic-UI view, decoded by `dynamic_ui::decode_view`.
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "optional_view"
        )]
        #[specta(optional, type = View)]
        view: Option<View>,
    },
    /// A row in the object menu of the given object types.
    #[serde(rename_all = "camelCase")]
    ObjectAction {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        object_types: Vec<ObjectType>,
        selection: Selection,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        destructive: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = IconName)]
        icon: Option<IconName>,
        handler: HandlerName,
    },
    /// A command palette entry.
    #[serde(rename_all = "camelCase")]
    Command {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        keyword_keys: Vec<MessageKey>,
        handler: HandlerName,
    },
    /// A section of the package detail page.
    #[serde(rename_all = "camelCase")]
    SettingsPage {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        handler: HandlerName,
    },
    /// The renderer of one of this package's agent tools in a conversation.
    #[serde(rename_all = "camelCase")]
    ChatCard {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        /// The id of an `agentTool` of the same package.
        tool: LocalId,
        render: ChatCardRender,
        /// Required when `render` is `component`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = HandlerName)]
        handler: Option<HandlerName>,
        /// The JSON Schema of the one answer the card submits.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = specta_typescript::Unknown)]
        answer_schema: Option<JsonObject>,
    },
    /// A handler of host events, delivered at least once by `eventId`.
    #[serde(rename_all = "camelCase")]
    EventHandler {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        events: Vec<EventName>,
        runs_on: HandlerSide,
        handler: HandlerName,
    },
    /// A tool the model calls as `ext__<package>__<tool>`.
    #[serde(rename_all = "camelCase")]
    AgentTool {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// English text for the model. The only display text in a manifest.
        description: String,
        hint: ToolHint,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        open_world: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        idempotent: bool,
        /// JSON Schema of the arguments; no `oneOf`, `anyOf` or `allOf` at the root.
        #[specta(type = specta_typescript::Unknown)]
        input_schema: JsonObject,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = specta_typescript::Unknown)]
        output_schema: Option<JsonObject>,
        /// Capabilities the broker checks on every call.
        requires: Vec<Capability>,
        /// Sent with every request instead of through tool search. At most 2 per package.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        always_listed: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = ToolLimits)]
        limits: Option<ToolLimits>,
        handler: HandlerName,
    },
    /// A server task the scheduler runs every `everySeconds` (60 to 86400), or
    /// with `runsOn: "web"` a web task the package starts on demand through
    /// `Host.tasks` (no `everySeconds`).
    #[serde(rename_all = "camelCase")]
    BackgroundTask {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        /// `server` when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = HandlerSide)]
        runs_on: Option<HandlerSide>,
        /// Required on the server, left out on the web.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = u32)]
        every_seconds: Option<u32>,
        requires: Vec<Capability>,
        handler: HandlerName,
    },
    /// The holder of the shared slot `scheme`: one per profile.
    #[serde(rename_all = "camelCase")]
    ExecutorAdapter {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        scheme: LocalId,
        handler: HandlerName,
    },
    /// Strictly advisory pre-tool-call hook (v0.2, D11). May narrow or recommend
    /// confirmation, but can never override a host policy Deny or weaken a Hold.
    #[serde(rename_all = "camelCase")]
    BeforeToolCallAdvisor {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// Optional tool-name filters (empty means observe all eligible calls).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        tool_filters: Vec<String>,
        /// Timeout ceiling in ms (default and max 500 ms).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = u32)]
        timeout_ms: Option<u32>,
        handler: HandlerName,
    },
    /// Reversible CSS custom-property slot for chat and theme surfaces (v0.2, B07/B20).
    /// Disabling the package reverts every token to its prior value.
    #[serde(rename_all = "camelCase")]
    StyleSlot {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        slot: StyleSlotTarget,
        /// Allowlisted `--rox-chat-*` or `--rox-ext-*` custom properties this slot may write.
        allowed_tokens: Vec<CssTokenName>,
        /// Dynamic provider handler (mutually exclusive with static `tokens`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = HandlerName)]
        handler: Option<HandlerName>,
        /// Static declarative token values (mutually exclusive with `handler`).
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        #[specta(optional)]
        tokens: BTreeMap<CssTokenName, String>,
    },
    /// Sidebar grouping and bulk-action hook (v0.2, B08/B16).
    #[serde(rename_all = "camelCase")]
    SidebarGroup {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        target: SidebarTarget,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        supports_bulk_actions: bool,
        handler: HandlerName,
    },
    /// A component (`handler`) or a view (`view`) in a closed place of the
    /// host UI. An exclusive place has one holder the service picks; the
    /// built-in view shows when it fails.
    #[serde(rename_all = "camelCase")]
    Slot {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        slot: SlotId,
        /// Repeats the mode the place fixes.
        mode: SlotMode,
        /// Required for object places: the objects it shows for.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        object_types: Vec<ObjectType>,
        /// Narrows `chat-code-block` to languages and `document-preview` to
        /// document types. Empty holds every one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        qualifiers: Vec<LocalId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = HandlerName)]
        handler: Option<HandlerName>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "optional_view"
        )]
        #[specta(optional, type = View)]
        view: Option<View>,
    },
    /// Declarative operations over a host list. The host interprets them; no
    /// package code runs.
    #[serde(rename_all = "camelCase")]
    ContentTransform {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        target: TransformTarget,
        ops: Vec<TransformOp>,
    },
    /// Rows in a host menu of the composer: mentions, slash commands, the
    /// "+" menu, or a banner above the input. The handler returns data; the
    /// host owns the menu, search, keyboard and insertion.
    #[serde(rename_all = "camelCase")]
    ComposerSource {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        role: ComposerRole,
        handler: HandlerName,
    },
    // Agent context: static text and addresses a person reads before consent.
    /// Markdown the agent lists with `ListSkills` and reads with `ReadSkill`.
    #[serde(rename_all = "camelCase")]
    AgentSkill {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// The skill name the agent sees, at most 64 bytes.
        name: String,
        /// When to use the skill, English, at most 1 KiB.
        description: String,
        /// The instructions, at most 64 KiB.
        markdown: String,
        #[serde(default, skip_serializing_if = "AgentWhen::is_always")]
        #[specta(optional)]
        when: AgentWhen,
    },
    /// Static text added after the host instructions of a new session.
    #[serde(rename_all = "camelCase")]
    AgentInstructions {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// At most 2 KiB.
        text: String,
        #[serde(default, skip_serializing_if = "AgentWhen::is_always")]
        #[specta(optional)]
        when: AgentWhen,
    },
    /// A remote MCP server, reached through the host connector of `connection`.
    #[serde(rename_all = "camelCase")]
    McpServer {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// An `https` address.
        url: String,
        /// The `remoteMcp` entry whose allow list applies.
        connection: LocalId,
        #[serde(default, skip_serializing_if = "AgentWhen::is_always")]
        #[specta(optional)]
        when: AgentWhen,
    },
    /// A reversible light or dark theme supplying `--rox-*` CSS custom properties.
    #[serde(rename_all = "camelCase")]
    Theme {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        label_key: MessageKey,
        appearance: ThemeAppearance,
        tokens: BTreeMap<String, String>,
    },
    /// The editor or viewer of documents of the declared file types (host
    /// feature `documentProvider`). The host opens such a document in the
    /// `handler` component: in `edit` mode when the person may edit it and
    /// the package holds `documents.write`, otherwise in `preview` mode.
    #[serde(rename_all = "camelCase")]
    DocumentProvider {
        id: LocalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[specta(optional, type = LocalId)]
        part: Option<LocalId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        platforms: Vec<Platform>,
        title_key: MessageKey,
        /// The formats it opens. A profile holds one provider per file type.
        formats: Vec<DocumentFormat>,
        /// The operations it supports: at least one of `preview` and `edit`.
        capabilities: Vec<DocumentCapability>,
        /// The `agentTool`s of this package that act on its documents.
        /// Required with the `agentTools` capability, and only with it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        agent_tools: Vec<LocalId>,
        /// The component that shows, and in `edit` mode edits, a document.
        handler: HandlerName,
    },
}

/// Appearance polarity of a `theme` contribution.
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
pub enum ThemeAppearance {
    Light,
    Dark,
}

/// Typed representation of a `theme` contribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ThemeContribution {
    pub id: LocalId,
    pub label_key: MessageKey,
    pub appearance: ThemeAppearance,
    pub tokens: BTreeMap<String, String>,
}

/// One document format a `documentProvider` opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DocumentFormat {
    /// The file type of the document as Rox stores it, such as `html`.
    pub file_type: DocumentFileType,
    /// The version of the content format the provider reads and writes,
    /// from 1. The host hands it to the handler; it is not the SDK version.
    pub version: u32,
}

/// An operation a `documentProvider` supports.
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
pub enum DocumentCapability {
    /// Show a document.
    Preview,
    /// Edit a document in place.
    Edit,
    /// Create a new document.
    Create,
    /// Turn an uploaded file into a document.
    Import,
    /// Export a document to another format.
    Export,
    /// Offer templates to start a document from.
    Templates,
    /// Act on documents through the listed `agentTools`.
    AgentTools,
}

impl DocumentCapability {
    /// Whether the operation writes documents, so the package must declare
    /// `documents.write`. A person may leave that grant off: the provider
    /// then only shows documents.
    pub fn writes(self) -> bool {
        matches!(self, Self::Edit | Self::Create | Self::Import)
    }
}

/// Where an agent contribution applies. An empty list does not narrow.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AgentWhen {
    /// Project ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub projects: Vec<String>,
    /// Agent providers, for example `anthropic`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub providers: Vec<LocalId>,
}

impl AgentWhen {
    /// Whether it applies everywhere.
    pub fn is_always(&self) -> bool {
        self.projects.is_empty() && self.providers.is_empty()
    }
}

/// The longest `agentSkill` markdown, in bytes.
pub const MAX_AGENT_SKILL_BYTES: usize = 64 * 1024;
/// The longest `agentSkill` name, in bytes.
pub const MAX_AGENT_SKILL_NAME_BYTES: usize = 64;
/// The longest `agentSkill` description, in bytes.
pub const MAX_AGENT_SKILL_DESCRIPTION_BYTES: usize = 1024;
/// The longest `agentInstructions` text, in bytes.
pub const MAX_AGENT_INSTRUCTIONS_BYTES: usize = 2 * 1024;
/// The most instruction text one profile adds to a session, in bytes.
pub const MAX_PROFILE_INSTRUCTIONS_BYTES: usize = 8 * 1024;

/// The host menu a `composerSource` adds rows to.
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
pub enum ComposerRole {
    /// A group in the mentions menu.
    Mention,
    /// Commands in the slash menu, after the host's own.
    Slash,
    /// Items in the composer's "+" menu.
    Plus,
    /// A banner above the composer's input.
    Banner,
}

impl ComposerRole {
    /// The capabilities the handler's input needs. Mention and slash
    /// sources read what the user types.
    pub fn required_capabilities(self) -> &'static [Capability] {
        match self {
            Self::Mention | Self::Slash => &[Capability::MessagesRead],
            Self::Plus | Self::Banner => &[],
        }
    }
}

/// Most rows one `composerSource` shows per answer.
pub const MAX_COMPOSER_SOURCE_ROWS: usize = 20;
/// How long the menu waits for one source before it shows the others, in ms.
pub const COMPOSER_SOURCE_DEADLINE_MS: u32 = 300;

/// The kind of a contribution, without its fields.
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
pub enum ContributionKind {
    Panel,
    ObjectAction,
    Command,
    SettingsPage,
    ChatCard,
    EventHandler,
    AgentTool,
    BackgroundTask,
    ExecutorAdapter,
    BeforeToolCallAdvisor,
    StyleSlot,
    SidebarGroup,
    Slot,
    ContentTransform,
    ComposerSource,
    AgentSkill,
    AgentInstructions,
    McpServer,
    Theme,
    DocumentProvider,
}

/// Target surface for a reversible `styleSlot` contribution.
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
#[serde(rename_all = "kebab-case")]
pub enum StyleSlotTarget {
    ChatSurface,
    ChatMessage,
    ChatCodeBlock,
    ThemePreview,
}

/// Target list for a `sidebarGroup` contribution.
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
#[serde(rename_all = "kebab-case")]
pub enum SidebarTarget {
    Conversations,
    Agents,
    Tasks,
}

/// Where a contribution's handler runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum RunsOn {
    Web,
    Server,
    Executor,
}

/// A workspace object type from the closed list.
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
#[serde(rename_all = "kebab-case")]
pub enum ObjectType {
    Document,
    Task,
    Project,
    Channel,
    Message,
    EmailThread,
    File,
    AgentSession,
}

/// Where a panel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "kebab-case")]
pub enum PanelPlacement {
    Rail,
    Split,
    SidePanel,
}

/// How many objects an object action takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum Selection {
    Single,
    Multiple,
}

/// How a chat card renders its tool's result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum ChatCardRender {
    /// The tool result is a dynamic-UI view the core renderer draws.
    View,
    /// The package's Solid component draws it.
    Component,
}

/// Where an event handler runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum HandlerSide {
    Web,
    Server,
}

/// What an agent tool does to the workspace. Maps to `ToolKind`:
/// `ReadOnly`, `Additive`, `Destructive`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum ToolHint {
    Readonly,
    Write,
    Destructive,
}

/// Per-call limits of an agent tool; each only lowers the host default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ToolLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub timeout_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = u32)]
    pub max_result_bytes: Option<u32>,
}

/// An agent tool contribution, borrowed from [`Contribution::AgentTool`].
#[derive(Debug, Clone, Copy)]
pub struct AgentToolRef<'a> {
    pub id: &'a LocalId,
    pub title_key: &'a MessageKey,
    pub description: &'a str,
    pub hint: ToolHint,
    pub input_schema: &'a JsonObject,
    pub requires: &'a [Capability],
    pub always_listed: bool,
    pub limits: Option<&'a ToolLimits>,
}

/// Seconds between background runs.
pub const BACKGROUND_TASK_SECONDS: std::ops::RangeInclusive<u32> = 60..=86_400;

/// The longest model-facing tool name.
pub const MAX_TOOL_NAME_LEN: usize = 64;

/// At most this many tools of one package set `alwaysListed`.
pub const MAX_ALWAYS_LISTED: usize = 2;

/// Maximum timeout in ms for a `beforeToolCallAdvisor` hook.
pub const MAX_ADVISOR_TIMEOUT_MS: u32 = 500;

impl Contribution {
    /// The package-local id.
    pub fn id(&self) -> &LocalId {
        match self {
            Self::Panel { id, .. }
            | Self::ObjectAction { id, .. }
            | Self::Command { id, .. }
            | Self::SettingsPage { id, .. }
            | Self::ChatCard { id, .. }
            | Self::EventHandler { id, .. }
            | Self::AgentTool { id, .. }
            | Self::BackgroundTask { id, .. }
            | Self::ExecutorAdapter { id, .. }
            | Self::BeforeToolCallAdvisor { id, .. }
            | Self::StyleSlot { id, .. }
            | Self::SidebarGroup { id, .. }
            | Self::Slot { id, .. }
            | Self::ContentTransform { id, .. }
            | Self::ComposerSource { id, .. }
            | Self::AgentSkill { id, .. }
            | Self::AgentInstructions { id, .. }
            | Self::McpServer { id, .. }
            | Self::Theme { id, .. }
            | Self::DocumentProvider { id, .. } => id,
        }
    }

    /// The part that enables it, if any.
    pub fn part(&self) -> Option<&LocalId> {
        match self {
            Self::Panel { part, .. }
            | Self::ObjectAction { part, .. }
            | Self::Command { part, .. }
            | Self::SettingsPage { part, .. }
            | Self::ChatCard { part, .. }
            | Self::EventHandler { part, .. }
            | Self::AgentTool { part, .. }
            | Self::BackgroundTask { part, .. }
            | Self::ExecutorAdapter { part, .. }
            | Self::BeforeToolCallAdvisor { part, .. }
            | Self::StyleSlot { part, .. }
            | Self::SidebarGroup { part, .. }
            | Self::Slot { part, .. }
            | Self::ContentTransform { part, .. }
            | Self::ComposerSource { part, .. }
            | Self::AgentSkill { part, .. }
            | Self::AgentInstructions { part, .. }
            | Self::McpServer { part, .. }
            | Self::Theme { part, .. }
            | Self::DocumentProvider { part, .. } => part.as_ref(),
        }
    }

    /// Contribution-level platform restriction (empty inherits package `platforms`).
    pub fn platforms(&self) -> &[Platform] {
        match self {
            Self::Panel { platforms, .. }
            | Self::ObjectAction { platforms, .. }
            | Self::Command { platforms, .. }
            | Self::SettingsPage { platforms, .. }
            | Self::ChatCard { platforms, .. }
            | Self::EventHandler { platforms, .. }
            | Self::AgentTool { platforms, .. }
            | Self::BackgroundTask { platforms, .. }
            | Self::ExecutorAdapter { platforms, .. }
            | Self::BeforeToolCallAdvisor { platforms, .. }
            | Self::StyleSlot { platforms, .. }
            | Self::SidebarGroup { platforms, .. }
            | Self::Slot { platforms, .. }
            | Self::ContentTransform { platforms, .. }
            | Self::ComposerSource { platforms, .. }
            | Self::AgentSkill { platforms, .. }
            | Self::AgentInstructions { platforms, .. }
            | Self::McpServer { platforms, .. }
            | Self::Theme { platforms, .. }
            | Self::DocumentProvider { platforms, .. } => platforms,
        }
    }

    /// The kind, without the fields.
    pub fn kind(&self) -> ContributionKind {
        match self {
            Self::Panel { .. } => ContributionKind::Panel,
            Self::ObjectAction { .. } => ContributionKind::ObjectAction,
            Self::Command { .. } => ContributionKind::Command,
            Self::SettingsPage { .. } => ContributionKind::SettingsPage,
            Self::ChatCard { .. } => ContributionKind::ChatCard,
            Self::EventHandler { .. } => ContributionKind::EventHandler,
            Self::AgentTool { .. } => ContributionKind::AgentTool,
            Self::BackgroundTask { .. } => ContributionKind::BackgroundTask,
            Self::ExecutorAdapter { .. } => ContributionKind::ExecutorAdapter,
            Self::BeforeToolCallAdvisor { .. } => ContributionKind::BeforeToolCallAdvisor,
            Self::StyleSlot { .. } => ContributionKind::StyleSlot,
            Self::SidebarGroup { .. } => ContributionKind::SidebarGroup,
            Self::Slot { .. } => ContributionKind::Slot,
            Self::ContentTransform { .. } => ContributionKind::ContentTransform,
            Self::ComposerSource { .. } => ContributionKind::ComposerSource,
            Self::AgentSkill { .. } => ContributionKind::AgentSkill,
            Self::AgentInstructions { .. } => ContributionKind::AgentInstructions,
            Self::McpServer { .. } => ContributionKind::McpServer,
            Self::Theme { .. } => ContributionKind::Theme,
            Self::DocumentProvider { .. } => ContributionKind::DocumentProvider,
        }
    }

    /// The handler name, if the contribution has code.
    pub fn handler(&self) -> Option<&HandlerName> {
        match self {
            Self::Panel { handler, .. }
            | Self::ChatCard { handler, .. }
            | Self::StyleSlot { handler, .. }
            | Self::Slot { handler, .. } => handler.as_ref(),
            Self::ContentTransform { .. }
            | Self::AgentSkill { .. }
            | Self::AgentInstructions { .. }
            | Self::McpServer { .. }
            | Self::Theme { .. } => None,
            Self::ObjectAction { handler, .. }
            | Self::Command { handler, .. }
            | Self::SettingsPage { handler, .. }
            | Self::EventHandler { handler, .. }
            | Self::AgentTool { handler, .. }
            | Self::BackgroundTask { handler, .. }
            | Self::ExecutorAdapter { handler, .. }
            | Self::BeforeToolCallAdvisor { handler, .. }
            | Self::SidebarGroup { handler, .. }
            | Self::ComposerSource { handler, .. }
            | Self::DocumentProvider { handler, .. } => Some(handler),
        }
    }

    /// Where the handler runs.
    pub fn runs_on(&self) -> RunsOn {
        match self {
            Self::BackgroundTask {
                runs_on: Some(HandlerSide::Web),
                ..
            } => RunsOn::Web,
            Self::EventHandler {
                runs_on: HandlerSide::Server,
                ..
            }
            | Self::AgentTool { .. }
            | Self::BackgroundTask { .. }
            | Self::BeforeToolCallAdvisor { .. } => RunsOn::Server,
            Self::ExecutorAdapter { .. } => RunsOn::Executor,
            _ => RunsOn::Web,
        }
    }

    /// The capabilities the broker checks for every run.
    pub fn requires(&self) -> &[Capability] {
        match self {
            Self::AgentTool { requires, .. } | Self::BackgroundTask { requires, .. } => requires,
            _ => &[],
        }
    }

    /// The capabilities the host data of a place or list needs: what a
    /// `slot` or `contentTransform` reads. The package must declare each.
    pub fn surface_requirements(&self) -> Vec<Capability> {
        let mut needs: Vec<Capability> = match self {
            Self::Slot {
                slot, object_types, ..
            } => slot
                .required_capabilities()
                .iter()
                .copied()
                .chain(object_types.iter().map(|object| read_capability(*object)))
                .collect(),
            Self::ContentTransform { target, .. } => target.required_capabilities().to_vec(),
            Self::ComposerSource { role, .. } => role.required_capabilities().to_vec(),
            // It reads the documents it opens. Writing is checked apart:
            // `documents.write` may be optional (see `DocumentCapability::writes`).
            Self::DocumentProvider { .. } => vec![Capability::DocumentsRead],
            _ => Vec::new(),
        };
        needs.sort_unstable();
        needs.dedup();
        needs
    }

    /// The agent tool fields, when this is an agent tool.
    pub fn as_agent_tool(&self) -> Option<AgentToolRef<'_>> {
        match self {
            Self::AgentTool {
                id,
                title_key,
                description,
                hint,
                input_schema,
                requires,
                always_listed,
                limits,
                ..
            } => Some(AgentToolRef {
                id,
                title_key,
                description,
                hint: *hint,
                input_schema,
                requires,
                always_listed: *always_listed,
                limits: limits.as_ref(),
            }),
            _ => None,
        }
    }

    /// The typed theme fields, when this is a theme contribution.
    pub fn as_theme(&self) -> Option<ThemeContribution> {
        match self {
            Self::Theme {
                id,
                label_key,
                appearance,
                tokens,
                ..
            } => Some(ThemeContribution {
                id: id.clone(),
                label_key: label_key.clone(),
                appearance: *appearance,
                tokens: tokens.clone(),
            }),
            _ => None,
        }
    }

    /// The message keys the contribution names.
    pub fn message_keys(&self) -> Vec<&MessageKey> {
        match self {
            Self::Command {
                title_key,
                keyword_keys,
                ..
            } => std::iter::once(title_key).chain(keyword_keys).collect(),
            Self::Panel { title_key, .. }
            | Self::ObjectAction { title_key, .. }
            | Self::SettingsPage { title_key, .. }
            | Self::AgentTool { title_key, .. }
            | Self::ExecutorAdapter { title_key, .. }
            | Self::BeforeToolCallAdvisor { title_key, .. }
            | Self::StyleSlot { title_key, .. }
            | Self::SidebarGroup { title_key, .. }
            | Self::Slot { title_key, .. }
            | Self::ComposerSource { title_key, .. }
            | Self::AgentSkill { title_key, .. }
            | Self::AgentInstructions { title_key, .. }
            | Self::McpServer { title_key, .. }
            | Self::Theme {
                label_key: title_key,
                ..
            }
            | Self::DocumentProvider { title_key, .. } => vec![title_key],
            Self::ContentTransform { title_key, ops, .. } => std::iter::once(title_key)
                .chain(ops.iter().filter_map(TransformOp::label_key))
                .collect(),
            Self::ChatCard { .. } | Self::EventHandler { .. } | Self::BackgroundTask { .. } => {
                vec![]
            }
        }
    }
}

/// The model-facing name of a package tool: `ext__<package>__<tool>`, with
/// `.` and `-` of the package id and `-` of the tool id replaced by `_`.
/// Routing reads the registration, never this name.
pub fn model_tool_name(package: &PackageId, tool: &LocalId) -> String {
    format!(
        "ext__{}__{}",
        package.as_str().replace(['.', '-'], "_"),
        tool.as_str().replace('-', "_")
    )
}

/// The v0.2 events: name, side and the capabilities a delivery needs.
pub const EVENTS: [(&str, HandlerSide, &[Capability]); 13] = [
    (
        "session.opened",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.turn-started",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.turn-finished",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.turn-interrupted",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.closed",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.plan-updated",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.share-changed",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "task.linked",
        HandlerSide::Server,
        &[Capability::TasksRead, Capability::SessionsRead],
    ),
    (
        "card.answered",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "tool.before-execute",
        HandlerSide::Server,
        &[Capability::SessionsRead],
    ),
    (
        "session.updated",
        HandlerSide::Web,
        &[Capability::SessionsRead],
    ),
    ("object.opened", HandlerSide::Web, &[]),
    ("notification.received", HandlerSide::Web, &[]),
];

fn optional_view<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<View>, D::Error> {
    dynamic_ui::deserialize_view(deserializer).map(Some)
}
