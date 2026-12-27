//! The closed places a `slot` fills and the lists a `contentTransform`
//! changes. Each place fixes its mode and the capabilities its props need;
//! each list fixes the fields an operation may name.

use crate::capability::Capability;
use crate::contribution::ObjectType;
use crate::ids::MessageKey;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// A place in the host UI a `slot` contribution fills.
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
pub enum SlotId {
    /// A badge beside an object's title in its header.
    ObjectHeaderBadge,
    /// A badge at the end of an object's row in a list.
    EntityRowBadge,
    /// A button in the header of a split pane.
    PaneHeaderAction,
    /// A section in the inspector of a split pane.
    PaneInspectorSection,
    /// A row under an agent message.
    ChatMessageFooter,
    /// A control beside the composer's input.
    ComposerAccessory,
    /// An item in the status bar.
    StatusBarItem,
    /// A floating panel above the window. No shipped package turns it on by default.
    AppOverlay,
    /// The renderer of a fenced code block in a message, per language.
    ChatCodeBlock,
    /// The preview of a document, per document type.
    DocumentPreview,
    /// The card of a task.
    TaskCard,
    /// A button in the actions of a message, in a channel and in agent chat.
    ChatMessageAction,
    /// A line of metadata under a message.
    ChatMessageMeta,
    /// The view of a tool's result in agent chat, per tool name.
    ToolResultView,
    /// Details under a pending approval. The host keeps the decision buttons.
    ApprovalDetail,
    /// A section of the home screen.
    HomeSection,
    /// A section of the general settings.
    SettingsSection,
    /// A status mark in a session row of the sidebar.
    SessionRowStatus,
    /// A button in a session row of the sidebar.
    SessionRowAction,
    /// The renderer of a standalone `::name{attr="val"}` message directive, per directive name.
    MessageDirective,
    /// The renderer of a unified diff view.
    DiffRenderer,
    /// An action control in the preview/browser toolbar.
    BrowserToolbarAction,
    /// The renderer of a pending approval or interaction, per interaction kind.
    PendingInteraction,
    /// A disclosure section in the outer sidebar footer.
    SidebarFooterDisclosure,
    /// The icon of an AI provider, per provider id.
    ProviderIcon,
    /// An additive row strip in an agent or channel thread header.
    ThreadHeaderRow,
    /// An additive menu control beside the composer Send button.
    ComposerSendMenu,
}

/// Whether many packages fill a place side by side or one holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum SlotMode {
    /// Every enabled contribution shows, in key order.
    Additive,
    /// One holder replaces the built-in view; the built-in view stays the fallback.
    Exclusive,
}

impl SlotId {
    pub const ALL: [Self; 27] = [
        Self::ObjectHeaderBadge,
        Self::EntityRowBadge,
        Self::PaneHeaderAction,
        Self::PaneInspectorSection,
        Self::ChatMessageFooter,
        Self::ComposerAccessory,
        Self::StatusBarItem,
        Self::AppOverlay,
        Self::ChatCodeBlock,
        Self::DocumentPreview,
        Self::TaskCard,
        Self::ChatMessageAction,
        Self::ChatMessageMeta,
        Self::ToolResultView,
        Self::ApprovalDetail,
        Self::HomeSection,
        Self::SettingsSection,
        Self::SessionRowStatus,
        Self::SessionRowAction,
        Self::MessageDirective,
        Self::DiffRenderer,
        Self::BrowserToolbarAction,
        Self::PendingInteraction,
        Self::SidebarFooterDisclosure,
        Self::ProviderIcon,
        Self::ThreadHeaderRow,
        Self::ComposerSendMenu,
    ];

    /// The wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ObjectHeaderBadge => "object-header-badge",
            Self::EntityRowBadge => "entity-row-badge",
            Self::PaneHeaderAction => "pane-header-action",
            Self::PaneInspectorSection => "pane-inspector-section",
            Self::ChatMessageFooter => "chat-message-footer",
            Self::ComposerAccessory => "composer-accessory",
            Self::StatusBarItem => "status-bar-item",
            Self::AppOverlay => "app-overlay",
            Self::ChatCodeBlock => "chat-code-block",
            Self::DocumentPreview => "document-preview",
            Self::TaskCard => "task-card",
            Self::ChatMessageAction => "chat-message-action",
            Self::ChatMessageMeta => "chat-message-meta",
            Self::ToolResultView => "tool-result-view",
            Self::ApprovalDetail => "approval-detail",
            Self::HomeSection => "home-section",
            Self::SettingsSection => "settings-section",
            Self::SessionRowStatus => "session-row-status",
            Self::SessionRowAction => "session-row-action",
            Self::MessageDirective => "message-directive",
            Self::DiffRenderer => "diff-renderer",
            Self::BrowserToolbarAction => "browser-toolbar-action",
            Self::PendingInteraction => "pending-interaction",
            Self::SidebarFooterDisclosure => "sidebar-footer-disclosure",
            Self::ProviderIcon => "provider-icon",
            Self::ThreadHeaderRow => "thread-header-row",
            Self::ComposerSendMenu => "composer-send-menu",
        }
    }

    /// The mode the place fixes; a manifest repeats it.
    pub fn mode(self) -> SlotMode {
        match self {
            Self::ChatCodeBlock
            | Self::DocumentPreview
            | Self::TaskCard
            | Self::ToolResultView
            | Self::MessageDirective
            | Self::DiffRenderer
            | Self::PendingInteraction
            | Self::ProviderIcon => SlotMode::Exclusive,
            _ => SlotMode::Additive,
        }
    }

    /// The capabilities the props of the place need, besides the read right
    /// of each declared object type ([`SlotId::takes_object_types`]).
    pub fn required_capabilities(self) -> &'static [Capability] {
        match self {
            Self::ChatMessageFooter
            | Self::ChatCodeBlock
            | Self::ComposerAccessory
            | Self::ChatMessageAction
            | Self::ChatMessageMeta
            | Self::ToolResultView
            | Self::MessageDirective => &[Capability::MessagesRead],
            Self::ApprovalDetail
            | Self::SessionRowStatus
            | Self::SessionRowAction
            | Self::PendingInteraction
            | Self::ThreadHeaderRow => &[Capability::SessionsRead],
            Self::DocumentPreview => &[Capability::DocumentsRead],
            Self::TaskCard => &[Capability::TasksRead],
            Self::ObjectHeaderBadge
            | Self::EntityRowBadge
            | Self::PaneHeaderAction
            | Self::PaneInspectorSection
            | Self::StatusBarItem
            | Self::AppOverlay
            | Self::HomeSection
            | Self::SettingsSection
            | Self::DiffRenderer
            | Self::BrowserToolbarAction
            | Self::SidebarFooterDisclosure
            | Self::ProviderIcon
            | Self::ComposerSendMenu => &[],
        }
    }

    /// True when a contribution names the object types it shows for.
    pub fn takes_object_types(self) -> bool {
        matches!(
            self,
            Self::ObjectHeaderBadge
                | Self::EntityRowBadge
                | Self::PaneHeaderAction
                | Self::PaneInspectorSection
        )
    }

    /// True when a contribution may narrow the place by qualifier: the
    /// language of a code block, the type or extension of a document, the name
    /// of a tool, a message directive, an interaction kind, or a provider id.
    pub fn takes_qualifiers(self) -> bool {
        matches!(
            self,
            Self::ChatCodeBlock
                | Self::DocumentPreview
                | Self::ToolResultView
                | Self::MessageDirective
                | Self::PendingInteraction
                | Self::ProviderIcon
        )
    }
}

/// Normalize a `document-preview` `fileOpener` value (such as `.sqlite`,
/// `.parquet`, `.jsonl`, `.sql`, `.docx`, `.pdf`, or a filename) into a
/// manifest qualifier slug.
pub fn normalize_document_preview_qualifier(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return None;
    }
    let ext = if let Some(stripped) = trimmed.strip_prefix('.') {
        stripped
    } else if let Some((_, after_dot)) = trimmed.rsplit_once('.') {
        after_dot
    } else {
        trimmed.as_str()
    };
    let normalized: String = ext
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    let normalized = normalized.trim_matches('-');
    if normalized.is_empty() || normalized.len() > 48 || normalized == "unknown" {
        return None;
    }
    if !normalized.as_bytes()[0].is_ascii_lowercase() {
        return None;
    }
    Some(normalized.to_owned())
}

/// The capability that reads one object type.
pub fn read_capability(object_type: ObjectType) -> Capability {
    match object_type {
        ObjectType::Document => Capability::DocumentsRead,
        ObjectType::Task => Capability::TasksRead,
        ObjectType::Project => Capability::ProjectsRead,
        ObjectType::Channel | ObjectType::Message | ObjectType::EmailThread => {
            Capability::MessagesRead
        }
        ObjectType::File => Capability::AttachmentsRead,
        ObjectType::AgentSession => Capability::SessionsRead,
    }
}

/// The key of an exclusive place's holder: `<slot>` or `<slot>:<qualifier>`.
pub fn holder_key(slot: SlotId, qualifier: Option<&str>) -> String {
    match qualifier {
        Some(qualifier) => format!("{}:{qualifier}", slot.as_str()),
        None => slot.as_str().to_owned(),
    }
}

/// A list whose display a `contentTransform` changes.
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
pub enum TransformTarget {
    /// Task lists.
    TaskList,
    /// The conversation list of the sidebar.
    ConversationList,
    /// The messages of a conversation.
    MessageList,
}

impl TransformTarget {
    pub const ALL: [Self; 3] = [Self::TaskList, Self::ConversationList, Self::MessageList];

    /// The wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TaskList => "task-list",
            Self::ConversationList => "conversation-list",
            Self::MessageList => "message-list",
        }
    }

    /// The item fields an operation may name. The web host reads the same list.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            Self::TaskList => &[
                "status",
                "priority",
                "assigneeId",
                "projectId",
                "title",
                "dueDate",
            ],
            Self::ConversationList => &["title", "status", "pinned", "updatedAt", "agentId"],
            Self::MessageList => &["role", "authorId", "createdAt"],
        }
    }

    /// The capabilities reading the list needs.
    pub fn required_capabilities(self) -> &'static [Capability] {
        match self {
            Self::TaskList => &[Capability::TasksRead],
            Self::ConversationList => &[Capability::SessionsRead],
            Self::MessageList => &[Capability::MessagesRead],
        }
    }
}

/// Items whose field holds one of the values. Values compare as strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FieldMatch {
    pub field: String,
    pub values: Vec<String>,
}

/// One declarative operation of a `contentTransform`. The host interprets it;
/// no package code runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum TransformOp {
    /// Hide matching items. The list shows how many and offers to show them.
    #[serde(rename_all = "camelCase")]
    HideWhere { when: FieldMatch },
    /// Add a badge to matching items.
    #[serde(rename_all = "camelCase")]
    BadgeWhere {
        when: FieldMatch,
        label_key: MessageKey,
    },
    /// Show another label on matching items.
    #[serde(rename_all = "camelCase")]
    Relabel {
        when: FieldMatch,
        label_key: MessageKey,
    },
    /// Order the items by a field.
    #[serde(rename_all = "camelCase")]
    SortBy {
        field: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[specta(optional)]
        descending: bool,
    },
    /// Group the items by a field.
    #[serde(rename_all = "camelCase")]
    GroupBy { field: String },
}

/// Most operations one `contentTransform` holds.
pub const MAX_TRANSFORM_OPS: usize = 16;

impl TransformOp {
    /// The fields the operation names.
    pub fn fields(&self) -> Vec<&str> {
        match self {
            Self::HideWhere { when }
            | Self::BadgeWhere { when, .. }
            | Self::Relabel { when, .. } => vec![when.field.as_str()],
            Self::SortBy { field, .. } | Self::GroupBy { field } => vec![field.as_str()],
        }
    }

    /// The message key the operation shows, if any.
    pub fn label_key(&self) -> Option<&MessageKey> {
        match self {
            Self::BadgeWhere { label_key, .. } | Self::Relabel { label_key, .. } => Some(label_key),
            Self::HideWhere { .. } | Self::SortBy { .. } | Self::GroupBy { .. } => None,
        }
    }
}
