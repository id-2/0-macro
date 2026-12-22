//! Machine-readable surface catalog shared by `surfaces.json`, the web Plugin Guide,
//! and the `ReadExtensionSurfaces` management tool.

use crate::capability::{Capability, CapabilityStatus, ScopeForm};
use crate::contribution::{
    COMPOSER_SOURCE_DEADLINE_MS, ComposerRole, ContributionKind, MAX_ADVISOR_TIMEOUT_MS,
    MAX_AGENT_INSTRUCTIONS_BYTES, MAX_AGENT_SKILL_BYTES, MAX_ALWAYS_LISTED,
    MAX_COMPOSER_SOURCE_ROWS, SidebarTarget, StyleSlotTarget,
};
use crate::ids::CssTokenName;
use crate::surface::{MAX_TRANSFORM_OPS, SlotId, SlotMode, TransformTarget};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Complete extension surface catalog for authors and agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceCatalog {
    /// SDK version this catalog describes.
    pub sdk_version: String,
    /// Manifest format version (`1`).
    pub manifest_version: u32,
    /// Every contribution kind supported by `rox-extension.json`.
    pub contribution_kinds: Vec<ContributionKindSurface>,
    /// Closed list of host UI slots (`kind: "slot"`).
    pub slots: Vec<SlotSurface>,
    /// Closed capability vocabulary (`permissions`).
    pub capabilities: Vec<CapabilitySurface>,
    /// Declarative list transforms (`kind: "contentTransform"`).
    pub transforms: TransformCatalogSurface,
    /// Host events, composer roles, style slots, and sidebar grouping targets.
    pub hooks: HookCatalogSurface,
    /// Safe mode, error budget, and temporary enablement rules.
    pub safe_mode: SafeModeCatalogSurface,
}

/// Metadata for one `ContributionKind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ContributionKindSurface {
    pub kind: ContributionKind,
    pub runs_on: String,
    pub summary: String,
    pub required_fields: Vec<String>,
    pub fallback_rule: String,
    pub example_json: String,
}

/// Metadata for one `SlotId`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlotSurface {
    pub id: SlotId,
    pub mode: SlotMode,
    pub summary: String,
    pub props_summary: String,
    pub required_capabilities: Vec<Capability>,
    pub takes_object_types: bool,
    pub takes_qualifiers: bool,
    pub fallback_rule: String,
}

/// Metadata for one `Capability`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitySurface {
    pub capability: Capability,
    pub status: CapabilityStatus,
    pub allows_standing_grant: bool,
    pub is_executor: bool,
    pub scope_forms: Vec<ScopeForm>,
    pub summary: String,
}

/// Declarative list transform catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransformCatalogSurface {
    pub max_ops_per_contribution: usize,
    pub operations: Vec<String>,
    pub contract_rule: String,
    pub targets: Vec<TransformTargetSurface>,
}

/// Metadata for one `TransformTarget`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransformTargetSurface {
    pub target: TransformTarget,
    pub summary: String,
    pub fields: Vec<String>,
    pub required_capabilities: Vec<Capability>,
}

/// Events, composer roles, style slots, and sidebar group targets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HookCatalogSurface {
    pub events: Vec<EventSurface>,
    pub composer_roles: Vec<ComposerRoleSurface>,
    pub style_slots: Vec<StyleSlotSurface>,
    pub sidebar_targets: Vec<SidebarTargetSurface>,
    pub advisor_timeout_ms: u32,
    pub max_always_listed_tools: usize,
    pub max_agent_skill_bytes: usize,
    pub max_agent_instructions_bytes: usize,
}

/// Subscribable host event topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventSurface {
    pub name: String,
    pub runs_on: String,
    pub payload_summary: String,
}

/// Composer source role metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ComposerRoleSurface {
    pub role: ComposerRole,
    pub summary: String,
    pub required_capabilities: Vec<Capability>,
    pub max_rows: usize,
    pub deadline_ms: u32,
}

/// Reversible CSS token slot metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StyleSlotSurface {
    pub slot: StyleSlotTarget,
    pub token_pattern: String,
    pub summary: String,
}

/// Sidebar grouping target metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SidebarTargetSurface {
    pub target: SidebarTarget,
    pub summary: String,
}

/// Safe mode, crash budget, and temporary enablement rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SafeModeCatalogSurface {
    pub contribution_error_limit: u32,
    pub contribution_error_window_ms: u32,
    pub temporary_enable_max_ttl_seconds: u32,
    pub reasons: Vec<String>,
    pub tab_query_param: String,
    pub agent_can_enter: bool,
    pub agent_can_exit: bool,
    pub summary: String,
}

const ALL_CONTRIBUTION_KINDS: [ContributionKind; 20] = [
    ContributionKind::Panel,
    ContributionKind::ObjectAction,
    ContributionKind::Command,
    ContributionKind::SettingsPage,
    ContributionKind::ChatCard,
    ContributionKind::EventHandler,
    ContributionKind::AgentTool,
    ContributionKind::BackgroundTask,
    ContributionKind::ExecutorAdapter,
    ContributionKind::BeforeToolCallAdvisor,
    ContributionKind::StyleSlot,
    ContributionKind::SidebarGroup,
    ContributionKind::Slot,
    ContributionKind::ContentTransform,
    ContributionKind::ComposerSource,
    ContributionKind::AgentSkill,
    ContributionKind::AgentInstructions,
    ContributionKind::McpServer,
    ContributionKind::Theme,
    ContributionKind::DocumentProvider,
];

const ALL_COMPOSER_ROLES: [ComposerRole; 4] = [
    ComposerRole::Mention,
    ComposerRole::Slash,
    ComposerRole::Plus,
    ComposerRole::Banner,
];

const ALL_STYLE_SLOTS: [StyleSlotTarget; 4] = [
    StyleSlotTarget::ChatSurface,
    StyleSlotTarget::ChatMessage,
    StyleSlotTarget::ChatCodeBlock,
    StyleSlotTarget::ThemePreview,
];

const ALL_SIDEBAR_TARGETS: [SidebarTarget; 3] = [
    SidebarTarget::Conversations,
    SidebarTarget::Agents,
    SidebarTarget::Tasks,
];

fn owned_vec(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn contribution_surface(kind: ContributionKind) -> ContributionKindSurface {
    let (runs_on, summary, required, fallback, example) = match kind {
        ContributionKind::Panel => (
            "web",
            "A Solid component or declarative view mounted in the rail, a split pane, or an object side panel.",
            &["id", "titleKey", "placement", "handler | view"][..],
            "Render errors stay inside ExtensionBoundary; rail panels respect the per-profile rail cap.",
            r##"{"kind":"panel","id":"inspector","titleKey":"panelTitle","placement":"side-panel","objectTypes":["agent-session"],"handler":"InspectorPanel"}"##,
        ),
        ContributionKind::ObjectAction => (
            "web",
            "An action item in the context or header menu for declared workspace object types.",
            &["id", "titleKey", "objectTypes", "selection", "handler"][..],
            "Throws and timeouts charge the package error budget without blocking host menus.",
            r##"{"kind":"objectAction","id":"export-task","titleKey":"exportTask","objectTypes":["task"],"selection":"single","handler":"exportTask"}"##,
        ),
        ContributionKind::Command => (
            "web",
            "A command palette action invoked by user search or shortcut.",
            &["id", "titleKey", "handler"][..],
            "Removed immediately on disable; handler throws report to health without closing the palette.",
            r##"{"kind":"command","id":"open-board","titleKey":"openBoard","handler":"openBoard"}"##,
        ),
        ContributionKind::SettingsPage => (
            "web",
            "A custom configuration section rendered inside the package detail view.",
            &["id", "titleKey", "handler"][..],
            "Isolated inside ExtensionBoundary so package detail actions remain usable.",
            r##"{"kind":"settingsPage","id":"preferences","titleKey":"prefsTitle","handler":"PreferencesSection"}"##,
        ),
        ContributionKind::ChatCard => (
            "web",
            "Interactive or declarative renderer for one of the package's own agentTool results.",
            &["id", "tool", "render"][..],
            "Falls back to the standard tool call summary if the card component throws.",
            r##"{"kind":"chatCard","id":"cost-card","tool":"cost-status","render":"component","handler":"CostCard"}"##,
        ),
        ContributionKind::EventHandler => (
            "web | server",
            "At-least-once listener for allowlisted host or session lifecycle events.",
            &["id", "events", "runsOn", "handler"][..],
            "Handlers must be idempotent by eventId; repeated throws charge the error budget.",
            r##"{"kind":"eventHandler","id":"on-turn","events":["session.turn-finished"],"runsOn":"server","handler":"onTurnFinished"}"##,
        ),
        ContributionKind::AgentTool => (
            "server",
            "Model-callable tool exposed as ext__<package>__<tool> after schema and capability checks.",
            &[
                "id",
                "titleKey",
                "description",
                "hint",
                "inputSchema",
                "requires",
                "handler",
            ][..],
            "Tools without a server handler report handler_missing in health and are omitted from agent turns.",
            r##"{"kind":"agentTool","id":"cost-status","titleKey":"costStatus","description":"Read session cost totals","hint":"readonly","inputSchema":{"type":"object"},"requires":["usage.read"],"handler":"toolCostStatus"}"##,
        ),
        ContributionKind::BackgroundTask => (
            "server",
            "Periodic server task scheduled every 60 to 86400 seconds under granted capabilities; with runsOn web, a task the package starts on demand through Host.tasks.",
            &["id", "everySeconds", "requires", "handler"][..],
            "Stopped immediately on disable, revocation, expiry, or safe mode.",
            r##"{"kind":"backgroundTask","id":"refresh","everySeconds":300,"requires":["sessions.read"],"handler":"runRefresh"}"##,
        ),
        ContributionKind::ExecutorAdapter => (
            "executor",
            "Exclusive holder for a runtime or resource scheme within a profile.",
            &["id", "titleKey", "scheme", "handler"][..],
            "Requires an online executor advertising the matching accept token and lease verification.",
            r##"{"kind":"executorAdapter","id":"terminal","titleKey":"terminalAdapter","scheme":"pty","handler":"terminalAdapter"}"##,
        ),
        ContributionKind::BeforeToolCallAdvisor => (
            "server",
            "Advisory pre-tool-call hook over redacted call metadata (500 ms ceiling).",
            &["id", "titleKey", "handler"][..],
            "Can only narrow or recommend hold; timeouts or throws pass without weakening host policy.",
            r##"{"kind":"beforeToolCallAdvisor","id":"review","titleKey":"actionReview","timeoutMs":300,"handler":"onBeforeToolCall"}"##,
        ),
        ContributionKind::StyleSlot => (
            "web",
            "Reversible CSS custom-property overrides restricted to --rox-chat-* and --rox-ext-* tokens.",
            &[
                "id",
                "titleKey",
                "slot",
                "allowedTokens",
                "tokens | handler",
            ][..],
            "Disabling the package restores every modified CSS custom property to its prior value.",
            r##"{"kind":"styleSlot","id":"surface","titleKey":"chatTheme","slot":"chat-surface","allowedTokens":["--rox-chat-accent"],"tokens":{"--rox-chat-accent":"#2563eb"}}"##,
        ),
        ContributionKind::SidebarGroup => (
            "web",
            "Projects custom groups and optional bulk actions onto conversations, agents, or tasks sidebars.",
            &["id", "titleKey", "target", "handler"][..],
            "Provider throws are isolated and leave the built-in sidebar grouping intact.",
            r##"{"kind":"sidebarGroup","id":"by-repo","titleKey":"groupByRepo","target":"conversations","handler":"groupConversations"}"##,
        ),
        ContributionKind::Slot => (
            "web",
            "Mounts a component or view in one of 27 closed host UI places (additive or exclusive).",
            &["id", "titleKey", "slot", "mode", "handler | view"][..],
            "Exclusive slots render the built-in view while loading or after a render throw; 5 throws in 60s disable that contribution.",
            r##"{"kind":"slot","id":"sql-block","titleKey":"sqlRenderer","slot":"chat-code-block","mode":"exclusive","qualifiers":["sql"],"handler":"SqlCodeBlock"}"##,
        ),
        ContributionKind::ContentTransform => (
            "web",
            "Declarative list operations (hideWhere, badgeWhere, relabel, sortBy, groupBy) interpreted by the host.",
            &["id", "titleKey", "target", "ops"][..],
            "No package JS executes; hidden items display a Hidden N notice with a Show toggle, and id violations revert.",
            r##"{"kind":"contentTransform","id":"hide-done","titleKey":"hideDone","target":"task-list","ops":[{"op":"hideWhere","when":{"field":"status","values":["completed"]}}]}"##,
        ),
        ContributionKind::ComposerSource => (
            "web",
            "Supplies mention rows, slash commands, plus-menu items, or banners to host composer menus.",
            &["id", "titleKey", "role", "handler"][..],
            "Capped at 20 rows and 300 ms; inserted links remain plain Markdown after package removal.",
            r##"{"kind":"composerSource","id":"issues","titleKey":"linearIssues","role":"mention","handler":"queryIssues"}"##,
        ),
        ContributionKind::AgentSkill => (
            "server",
            "Static Markdown skill (up to 64 KiB) reviewed at consent time and listed to agents.",
            &["id", "titleKey", "name", "description", "markdown"][..],
            "User-authored skills take precedence on name collision; omitted in safe mode.",
            r##"{"kind":"agentSkill","id":"cost-guide","titleKey":"costSkill","name":"work-cost","description":"Check session token spend","markdown":"Use cost-status before large runs."}"##,
        ),
        ContributionKind::AgentInstructions => (
            "server",
            "Static instruction text (up to 2 KiB, 8 KiB per profile) appended for new sessions.",
            &["id", "titleKey", "text"][..],
            "Applies to new sessions only and never overrides host ToolGate decisions.",
            r##"{"kind":"agentInstructions","id":"glossary-note","titleKey":"glossaryHint","text":"Preserve backticked CLI flags when translating."}"##,
        ),
        ContributionKind::McpServer => (
            "server",
            "HTTPS remote MCP server routed through a declared remoteMcp connection allowlist.",
            &["id", "titleKey", "url", "connection"][..],
            "Requires HTTPS and an enabled connection grant; disconnected servers are skipped.",
            r##"{"kind":"mcpServer","id":"docs-mcp","titleKey":"docsServer","url":"https://mcp.example.com/sse","connection":"docs"}"##,
        ),
        ContributionKind::Theme => (
            "web",
            "Reversible light or dark theme supplying validated --rox-* CSS custom properties.",
            &["id", "labelKey", "appearance", "tokens"][..],
            "Disabling the package restores every modified --rox-* token to its prior value.",
            r##"{"kind":"theme","id":"slate-dark","labelKey":"slateDark","appearance":"dark","tokens":{"--rox-bg-page":"#0f172a"}}"##,
        ),
        ContributionKind::DocumentProvider => (
            "web",
            "Editor or viewer for documents of declared file types, opened in the file pane of Chat, Drive and split layout (needs compatibility.requires documentProvider).",
            &["id", "titleKey", "formats", "capabilities", "handler"][..],
            "Edit mode needs the person's edit access and documents.write; otherwise preview. When off or disabled, the document opens in the built-in file view with its original download.",
            r##"{"kind":"documentProvider","id":"deck","titleKey":"deckEditor","formats":[{"fileType":"html","version":1}],"capabilities":["preview","edit"],"handler":"deckEditor"}"##,
        ),
    };
    ContributionKindSurface {
        kind,
        runs_on: runs_on.to_owned(),
        summary: summary.to_owned(),
        required_fields: owned_vec(required),
        fallback_rule: fallback.to_owned(),
        example_json: example.to_owned(),
    }
}

fn slot_surface(id: SlotId) -> SlotSurface {
    let (summary, props_summary) = match id {
        SlotId::ObjectHeaderBadge => (
            "Badge beside an object's title in a split pane header.",
            "{ target: ObjectRef }",
        ),
        SlotId::EntityRowBadge => (
            "Badge at the trailing end of an entity row in a list.",
            "{ target: ObjectRef }",
        ),
        SlotId::PaneHeaderAction => (
            "Action control in the right-hand toolbar of a split pane header.",
            "{ target: ObjectRef }",
        ),
        SlotId::PaneInspectorSection => (
            "Section inside the side-panel inspector of a split pane.",
            "{ target: ObjectRef }",
        ),
        SlotId::ChatMessageFooter => (
            "Row rendered beneath a finished message in conversation views.",
            "{ sessionId: string, messageId: string, role: 'user' | 'assistant' }",
        ),
        SlotId::ComposerAccessory => (
            "Accessory control beside the composer action bar.",
            "{ sessionId?: string }",
        ),
        SlotId::StatusBarItem => ("Status item in the application status bar.", "{}"),
        SlotId::AppOverlay => ("Floating overlay above the application frame.", "{}"),
        SlotId::ChatCodeBlock => (
            "Exclusive renderer for fenced Markdown code blocks, optionally narrowed by language qualifier.",
            "{ language: string, code: string }",
        ),
        SlotId::DocumentPreview => (
            "Exclusive preview renderer for documents and files (fileOpener semantics), narrowed by normalized extension or type qualifiers such as sqlite, parquet, jsonl, sql, docx, or pdf.",
            "{ target: ObjectRef<'document'>, documentType: string }",
        ),
        SlotId::TaskCard => (
            "Exclusive task card body renderer.",
            "{ target: ObjectRef<'task'> }",
        ),
        SlotId::ChatMessageAction => (
            "Action button in a message action bar across channel and agent conversations.",
            "{ conversation: 'channel' | 'agent', conversationId: string, messageId: string, authorId?: string }",
        ),
        SlotId::ChatMessageMeta => (
            "Metadata item beneath a message across channel and agent conversations.",
            "{ conversation: 'channel' | 'agent', conversationId: string, messageId: string, authorId?: string }",
        ),
        SlotId::ToolResultView => (
            "Exclusive renderer for an agent tool call result, narrowed by normalized tool name qualifier.",
            "{ sessionId: string, callId: string, toolName: string, input: unknown, output: unknown, error?: string }",
        ),
        SlotId::ApprovalDetail => (
            "Supplemental detail beneath a pending approval request; host keeps the decision buttons.",
            "{ sessionId?: string, requestId: string, toolName?: string, summary: string }",
        ),
        SlotId::HomeSection => ("Section on the workspace Home screen.", "{}"),
        SlotId::SettingsSection => ("Section on the general Settings screen.", "{}"),
        SlotId::SessionRowStatus => (
            "Status indicator on an agent session row in the sidebar.",
            "{ sessionId: string, state: string }",
        ),
        SlotId::SessionRowAction => (
            "Trailing action on an agent session row in the sidebar.",
            "{ sessionId: string, state: string }",
        ),
        SlotId::MessageDirective => (
            "Exclusive renderer for standalone ::name{attr=\"val\"} directive lines in Markdown messages, narrowed by directive name qualifier.",
            "{ name: string, attrs: Record<string, string>, raw: string }",
        ),
        SlotId::DiffRenderer => (
            "Exclusive renderer for unified diffs in DiffView.",
            "{ path: string, patch: string, diffStyle: 'split' | 'unified' }",
        ),
        SlotId::BrowserToolbarAction => (
            "Additive action control in the inline preview and browser toolbar.",
            "{ targetUrl?: string, blockId?: string }",
        ),
        SlotId::PendingInteraction => (
            "Exclusive renderer beside a pending approval or interaction, narrowed by interaction kind qualifier; host keeps Approve and Deny controls.",
            "{ sessionId?: string, requestId: string, kind: string, toolName?: string, summary: string }",
        ),
        SlotId::SidebarFooterDisclosure => (
            "Additive disclosure control in the outer sidebar-next footer.",
            "{}",
        ),
        SlotId::ProviderIcon => (
            "Exclusive icon renderer for an AI provider, narrowed by provider id qualifier.",
            "{ provider: string, model?: string, class?: string }",
        ),
        SlotId::ThreadHeaderRow => (
            "Additive header strip beneath an agent or channel SplitHeader.",
            "{ conversation: 'agent' | 'channel', conversationId: string }",
        ),
        SlotId::ComposerSendMenu => (
            "Additive menu control beside the Send button in agent and channel composers.",
            "{ sessionId?: string, conversation: 'agent' | 'channel' }",
        ),
    };
    let mode = id.mode();
    let fallback_rule = match mode {
        SlotMode::Additive => {
            "Renders all live contributions in <packageId>/<contributionId> order; throwing contributions isolate and disable after 5 errors in 60s."
        }
        SlotMode::Exclusive => {
            "Service picks one deterministic holder in slotHolders; built-in host view renders while pending, on throw, or after 5 errors in 60s."
        }
    };
    SlotSurface {
        id,
        mode,
        summary: summary.to_owned(),
        props_summary: props_summary.to_owned(),
        required_capabilities: id.required_capabilities().to_vec(),
        takes_object_types: id.takes_object_types(),
        takes_qualifiers: id.takes_qualifiers(),
        fallback_rule: fallback_rule.to_owned(),
    }
}

fn capability_summary(capability: Capability) -> &'static str {
    match capability {
        Capability::TasksRead => "Read visible tasks and task metadata.",
        Capability::TasksWrite => "Update task status, assignee, or session links.",
        Capability::ProjectsRead => "Read visible project metadata.",
        Capability::SessionsRead => "Read visible agent sessions, plans, and redacted journals.",
        Capability::SessionsWrite => "Submit answers or rename editable agent sessions.",
        Capability::SessionsStart => "Start, fork, or import agent sessions.",
        Capability::SessionsLink => "Link an agent session to a task.",
        Capability::SessionsShare => "Grant or revoke non-escalating session shares.",
        Capability::MessagesWrite => "Post messages to authorized discussions.",
        Capability::ModelCall => "Complete bounded prompts with the session's selected model.",
        Capability::UsageRead => "Read per-session token and cost aggregates.",
        Capability::DocumentsRead => "Read authorized workspace documents.",
        Capability::DocumentsWrite => "Write markdown revisions to editable documents.",
        Capability::MemoryRead => "Read project-scoped memory entries.",
        Capability::MemoryWrite => "Write project-scoped memory entries.",
        Capability::AttachmentsRead => "Read authorized attachment metadata and bounded bytes.",
        Capability::RuntimesRead => "Read credential-free runtime availability and status.",
        Capability::MessagesRead => "Read message text and composer query prefixes.",
        Capability::FilesRead => "Read files under an authorized path prefix on a paired machine.",
        Capability::FilesWrite => {
            "Write files under an authorized path prefix on a paired machine."
        }
        Capability::NetworkConnect => "Make SSRF-guarded HTTPS requests to allowlisted hosts.",
        Capability::NetworkPublish => "Publish a local port lease on a paired machine.",
        Capability::ProcessLaunch => "Launch an allowlisted CLI tool lease on a paired machine.",
        Capability::ComputerControl => {
            "Control an interactive desktop session under a verified lease."
        }
        Capability::ConnectionsUse => "Call allowlisted tools on an enabled remote MCP connection.",
        Capability::ConnectionsManage => {
            "Inspect, test, toggle, or disconnect connections without reading secrets."
        }
        Capability::SecretsUse => {
            "Opaque-reference credential injection on allowlisted target hosts; raw secret bytes never leave the host."
        }
        Capability::CatalogPropose => {
            "Stage verified external catalog drafts into the curator review queue."
        }
        Capability::DictationTranscribe => {
            "Submit audio bytes to the trusted dictation transcription route."
        }
        Capability::UiSplit => "Open a host-minted ObjectRef in an adjacent split pane.",
        Capability::ProfileRead => "Reserved: read extension profile metadata.",
        Capability::ProfileWrite => "Reserved: propose extension profile changes.",
        Capability::AgentsDelegate => "Reserved: delegate subtasks across specialist agents.",
        Capability::JournalRead => {
            "Reserved: raw unredacted journal access (extensions use sessions.read)."
        }
    }
}

/// Build the canonical extension surface catalog.
/// The status the catalog advertises for each capability.
fn advertised_status(capability: Capability) -> CapabilityStatus {
    capability.status()
}

pub fn surface_catalog() -> SurfaceCatalog {
    SurfaceCatalog {
        sdk_version: crate::SDK_VERSION.to_owned(),
        manifest_version: crate::MANIFEST_FORMAT,
        contribution_kinds: ALL_CONTRIBUTION_KINDS
            .into_iter()
            .map(contribution_surface)
            .collect(),
        slots: SlotId::ALL.into_iter().map(slot_surface).collect(),
        capabilities: Capability::ALL
            .into_iter()
            .map(|capability| CapabilitySurface {
                capability,
                status: advertised_status(capability),
                allows_standing_grant: capability.allows_standing_grant(),
                is_executor: capability.is_executor(),
                scope_forms: capability.scope_forms().to_vec(),
                summary: capability_summary(capability).to_owned(),
            })
            .collect(),
        transforms: TransformCatalogSurface {
            max_ops_per_contribution: MAX_TRANSFORM_OPS,
            operations: owned_vec(&["hideWhere", "badgeWhere", "relabel", "sortBy", "groupBy"]),
            contract_rule: "Transforms run declaratively in key order; visible and hidden ids must remain a duplicate-free subset of input ids.".to_owned(),
            targets: TransformTarget::ALL
                .into_iter()
                .map(|target| TransformTargetSurface {
                    target,
                    summary: match target {
                        TransformTarget::TaskList => "Workspace and project task list views.",
                        TransformTarget::ConversationList => "Agent conversation list in the sidebar.",
                        TransformTarget::MessageList => "Messages rendered inside a conversation.",
                    }
                    .to_owned(),
                    fields: owned_vec(target.fields()),
                    required_capabilities: target.required_capabilities().to_vec(),
                })
                .collect(),
        },
        hooks: HookCatalogSurface {
            events: [
                (
                    "notification.received",
                    "web",
                    "{ notificationId: string, entityId?: string }",
                ),
                (
                    "object.opened",
                    "web",
                    "{ type: ObjectType, id: string }",
                ),
                (
                    "session.updated",
                    "web | server",
                    "{ sessionId: string, status: string }",
                ),
                (
                    "session.opened",
                    "server",
                    "{ sessionId: string, status: 'idle' }",
                ),
                (
                    "session.turn-started",
                    "server",
                    "{ sessionId: string, status: 'running' }",
                ),
                (
                    "session.turn-finished",
                    "server",
                    "{ sessionId: string, status: 'done' }",
                ),
                (
                    "session.closed",
                    "server",
                    "{ sessionId: string, status: 'done' }",
                ),
            ]
            .into_iter()
            .map(|(name, runs_on, payload_summary)| EventSurface {
                name: name.to_owned(),
                runs_on: runs_on.to_owned(),
                payload_summary: payload_summary.to_owned(),
            })
            .collect(),
            composer_roles: ALL_COMPOSER_ROLES
                .into_iter()
                .map(|role| ComposerRoleSurface {
                    role,
                    summary: match role {
                        ComposerRole::Mention => "Adds a section to the @ mentions menu.",
                        ComposerRole::Slash => {
                            "Appends commands to the / slash menu after host commands."
                        }
                        ComposerRole::Plus => {
                            "Adds items to the composer + attachment/action menu."
                        }
                        ComposerRole::Banner => {
                            "Renders a status banner above the composer surface."
                        }
                    }
                    .to_owned(),
                    required_capabilities: role.required_capabilities().to_vec(),
                    max_rows: MAX_COMPOSER_SOURCE_ROWS,
                    deadline_ms: COMPOSER_SOURCE_DEADLINE_MS,
                })
                .collect(),
            style_slots: ALL_STYLE_SLOTS
                .into_iter()
                .map(|slot| StyleSlotSurface {
                    slot,
                    token_pattern: CssTokenName::PATTERN.to_owned(),
                    summary: match slot {
                        StyleSlotTarget::ChatSurface => {
                            "Conversation container custom properties."
                        }
                        StyleSlotTarget::ChatMessage => {
                            "Per-message bubble and typography custom properties."
                        }
                        StyleSlotTarget::ChatCodeBlock => {
                            "Fenced code block custom properties."
                        }
                        StyleSlotTarget::ThemePreview => {
                            "Theme preview swatch custom properties."
                        }
                    }
                    .to_owned(),
                })
                .collect(),
            sidebar_targets: ALL_SIDEBAR_TARGETS
                .into_iter()
                .map(|target| SidebarTargetSurface {
                    target,
                    summary: match target {
                        SidebarTarget::Conversations => "Agent and chat conversation list.",
                        SidebarTarget::Agents => "Owned and teammate agent list.",
                        SidebarTarget::Tasks => "Tasks sidebar list.",
                    }
                    .to_owned(),
                })
                .collect(),
            advisor_timeout_ms: MAX_ADVISOR_TIMEOUT_MS,
            max_always_listed_tools: MAX_ALWAYS_LISTED,
            max_agent_skill_bytes: MAX_AGENT_SKILL_BYTES,
            max_agent_instructions_bytes: MAX_AGENT_INSTRUCTIONS_BYTES,
        },
        safe_mode: SafeModeCatalogSurface {
            contribution_error_limit: 5,
            contribution_error_window_ms: 60_000,
            temporary_enable_max_ttl_seconds: 3_600,
            reasons: owned_vec(&["manual", "launch", "crash_loop", "agent"]),
            tab_query_param: "?safe=1".to_owned(),
            agent_can_enter: true,
            agent_can_exit: false,
            summary: "Safe mode suspends all web and server extensions for the user without clearing per-package settings. Agents may enter safe mode; only a person can exit via the app banner.".to_owned(),
        },
    }
}
