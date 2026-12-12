//! Knowledge Base domain models, URI canonicalization, and errors.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Canonical URI scheme prefix for Knowledge Base items.
pub const KB_URI_PREFIX: &str = "rox://kb/";

/// Default pagination limit for KB search and Smart Group runs.
pub const DEFAULT_KB_LIMIT: i64 = 25;

/// Maximum pagination limit for KB search and Smart Group runs.
pub const MAX_KB_LIMIT: i64 = 100;

/// Kind discriminator stored inside `saved_view.config`.
pub const KB_SMART_GROUP_KIND: &str = "kb_smart_group";

/// Build the canonical `rox://kb/<document_id>` URI for a KB record.
pub fn kb_record_uri(document_id: &str) -> String {
    format!("{KB_URI_PREFIX}{document_id}")
}

/// Parse a raw document ID or canonical `rox://kb/<document_id>` URI.
///
/// Legacy or third-party URI schemes (`x-devonthink*`, `x-rox://`) are rejected.
pub fn parse_kb_record_id(input: &str) -> Result<String, KbError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(KbError::BadRequest("record id must not be empty".into()));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("x-devonthink") || lower.starts_with("x-rox://") {
        return Err(KbError::BadRequest(
            "unsupported URI scheme; only rox://kb/<id> is accepted".into(),
        ));
    }

    if let Some(rest) = trimmed.strip_prefix(KB_URI_PREFIX) {
        let id = rest.split(['?', '#']).next().unwrap_or("").trim();
        if id.is_empty() || id.contains('/') {
            return Err(KbError::BadRequest("invalid rox://kb/<id> URI".into()));
        }
        return Ok(id.to_string());
    }

    if trimmed.contains("://") {
        return Err(KbError::BadRequest(
            "unsupported URI scheme; only rox://kb/<id> is accepted".into(),
        ));
    }

    Ok(trimmed.to_string())
}

/// Domain errors for Knowledge Base operations.
#[derive(Debug, Error)]
pub enum KbError {
    /// Target record, group, database, or smart group was not found or not accessible.
    #[error("knowledge base item not found")]
    NotFound,
    /// Caller lacks permission for the requested action.
    #[error("unauthorized knowledge base operation")]
    Unauthorized,
    /// Caller-supplied input failed validation.
    #[error("{0}")]
    BadRequest(String),
    /// Conflicting state or duplicate resource constraint.
    #[error("{0}")]
    Conflict(String),
    /// Unexpected infrastructure error.
    #[error("internal knowledge base error: {0}")]
    Internal(#[from] anyhow::Error),
}

/// Inbox triage lifecycle state for a KB record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum InboxState {
    /// Captured into Universal Inbox and awaiting filing.
    Inbox,
    /// Filed into a Group folder.
    Filed,
    /// Archived out of active triage.
    Archived,
}

impl InboxState {
    /// Database string representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Filed => "filed",
            Self::Archived => "archived",
        }
    }

    /// Parse from database string value.
    pub fn parse(value: &str) -> Result<Self, KbError> {
        match value {
            "inbox" => Ok(Self::Inbox),
            "filed" => Ok(Self::Filed),
            "archived" => Ok(Self::Archived),
            other => Err(KbError::BadRequest(format!("invalid inboxState: {other}"))),
        }
    }
}

/// Provenance channel through which a KB record entered the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CaptureSource {
    /// Direct file upload.
    Upload,
    /// Drag-and-drop file capture in the web UI.
    DragDrop,
    /// Quick-capture Markdown/text dialog.
    QuickCapture,
    /// Web Clipper payload.
    WebClipper,
    /// Forwarded email / `.eml` ingest.
    MailForward,
    /// Share sheet / OS extension capture.
    Share,
    /// Created via MCP tool or SDK agent.
    Mcp,
    /// Seeded benchmark or demo item.
    Seed,
}

impl CaptureSource {
    /// Database string representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Upload => "upload",
            Self::DragDrop => "drag_drop",
            Self::QuickCapture => "quick_capture",
            Self::WebClipper => "web_clipper",
            Self::MailForward => "mail_forward",
            Self::Share => "share",
            Self::Mcp => "mcp",
            Self::Seed => "seed",
        }
    }

    /// Parse from database string value.
    pub fn parse(value: &str) -> Result<Self, KbError> {
        match value {
            "upload" => Ok(Self::Upload),
            "drag_drop" => Ok(Self::DragDrop),
            "quick_capture" => Ok(Self::QuickCapture),
            "web_clipper" => Ok(Self::WebClipper),
            "mail_forward" => Ok(Self::MailForward),
            "share" => Ok(Self::Share),
            "mcp" => Ok(Self::Mcp),
            "seed" => Ok(Self::Seed),
            other => Err(KbError::BadRequest(format!(
                "invalid captureSource: {other}"
            ))),
        }
    }
}

/// Tag Set scope for applying tags to KB records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum TagScope {
    /// Caller's personal Tag Set.
    User,
    /// Caller's team Tag Set.
    Team,
}

/// Sort column for KB search and Smart Group execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum KbSortField {
    /// Explicit relevance rank (`0.0..=1.0`).
    #[default]
    Rank,
    /// Record modification timestamp.
    UpdatedAt,
    /// Record creation timestamp.
    CreatedAt,
    /// Record title / filename.
    Name,
}

/// Sort direction for KB search and Smart Group execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    /// Ascending order.
    Asc,
    /// Descending order.
    #[default]
    Desc,
}

/// A tag applied to a KB record via `properties` Tag Sets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbTag {
    /// `property_options.id`.
    pub option_id: Uuid,
    /// Human-readable tag name (`property_options.string_value`).
    pub name: String,
    /// Optional hex color (`#RRGGBB`).
    pub color: Option<String>,
}

/// A Knowledge Base container backed by a root `"Project"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbDatabase {
    /// Sidecar `kb_databases.id` (UUIDv7).
    pub id: Uuid,
    /// Creator user ID.
    pub user_id: String,
    /// Optional owning team ID.
    pub team_id: Option<String>,
    /// Root `"Project"."id"` anchored 1:1 to this database.
    pub root_project_id: String,
    /// Display name.
    pub name: String,
    /// Optional description.
    pub description: String,
    /// Whether this database is the user's Universal Inbox database.
    pub is_default_inbox: bool,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// A nested Group folder inside a Knowledge Base, backed by `"Project"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbGroup {
    /// `"Project"."id"`.
    pub project_id: String,
    /// Owning `kb_databases.id`.
    pub kb_database_id: Uuid,
    /// Parent `"Project"."parentId"`.
    pub parent_project_id: Option<String>,
    /// Group name.
    pub name: String,
    /// True if this group represents the Inbox holding area.
    pub is_inbox_group: bool,
    /// Optional icon identifier.
    pub icon: Option<String>,
    /// Count of non-deleted KB records currently filed in this group.
    pub record_count: i64,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Filter predicate stored inside a KB Smart Group (`saved_view.config`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSmartGroupPredicate {
    /// Optional full-text query string.
    #[serde(default)]
    pub query: Option<String>,
    /// Restrict to a specific KB database.
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Restrict to a specific Group `"Project"."id"`.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Restrict to an inbox triage state.
    #[serde(default)]
    pub inbox_state: Option<InboxState>,
    /// Restrict to file extensions (e.g., `["pdf", "eml"]`).
    #[serde(default)]
    pub file_types: Vec<String>,
    /// Restrict to tag names (case-insensitive, e.g., `["research"]`).
    #[serde(default)]
    pub tag_names: Vec<String>,
    /// Restrict to explicit tag option UUIDs.
    #[serde(default)]
    pub tag_option_ids: Vec<Uuid>,
}

/// Persisted configuration stored in `saved_view.config` for KB Smart Groups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSmartGroupConfig {
    /// Must be `"kb_smart_group"`.
    pub kind: String,
    /// Schema version (`1`).
    pub version: i32,
    /// Filter predicate.
    #[serde(default)]
    pub predicate: KbSmartGroupPredicate,
    /// Sort column.
    #[serde(default)]
    pub sort: KbSortField,
    /// Sort direction.
    #[serde(default)]
    pub sort_direction: SortDirection,
    /// Result page size (clamped to `1..=100`, default `25`).
    #[serde(default = "default_limit")]
    pub limit: i64,
}

const fn default_limit() -> i64 {
    DEFAULT_KB_LIMIT
}

impl Default for KbSmartGroupConfig {
    fn default() -> Self {
        Self {
            kind: KB_SMART_GROUP_KIND.to_string(),
            version: 1,
            predicate: KbSmartGroupPredicate::default(),
            sort: KbSortField::Rank,
            sort_direction: SortDirection::Desc,
            limit: DEFAULT_KB_LIMIT,
        }
    }
}

/// A saved Smart Group backed by `public.saved_view`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSmartGroup {
    /// `saved_view.id`.
    pub id: Uuid,
    /// Smart Group display name.
    pub name: String,
    /// Owner user ID.
    pub user_id: String,
    /// Optional shared team ID.
    pub shared_team_id: Option<Uuid>,
    /// Optimistic revision number.
    pub revision: i64,
    /// Parsed Smart Group configuration.
    pub config: KbSmartGroupConfig,
    /// Live accessible record count matching this Smart Group.
    pub match_count: i64,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Condensed KB record row returned in search, Inbox, and Smart Group lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbRecordSummary {
    /// `"Document"."id"`.
    pub id: String,
    /// Canonical item link (`rox://kb/<id>`).
    pub uri: String,
    /// Owning KB database ID.
    pub kb_database_id: Uuid,
    /// Current Group `"Project"."id"` when filed or scoped.
    pub group_id: Option<String>,
    /// Current Group name.
    pub group_name: Option<String>,
    /// Record title / filename.
    pub name: String,
    /// Normalized file extension (`pdf`, `md`, `png`, `eml`, `txt`, etc.).
    pub file_type: String,
    /// Inbox triage state.
    pub inbox_state: InboxState,
    /// Capture source.
    pub capture_source: CaptureSource,
    /// Optional origin URL (Web Clipper).
    pub source_url: Option<String>,
    /// Raw byte length of captured payload.
    pub byte_size: i64,
    /// Short preview snippet from extracted text.
    pub snippet: String,
    /// Deterministic relevance score in `0.0..=1.0`.
    pub rank: f64,
    /// Applied tags.
    pub tags: Vec<KbTag>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Parsed RFC 5322 email headers and body for `.eml` previews.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct EmlParsedHeaders {
    /// `Subject` header.
    pub subject: Option<String>,
    /// `From` header.
    pub from: Option<String>,
    /// `To` header.
    pub to: Option<String>,
    /// `Date` header.
    pub date: Option<String>,
    /// `Message-ID` header.
    pub message_id: Option<String>,
    /// Extracted plain-text body.
    pub body_text: String,
    /// Optional raw HTML part when present.
    pub body_html: Option<String>,
}

/// Bidirectional `@link` neighbor from `comms_entity_mentions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbLink {
    /// Entity type (`document`, `channel`, `task`, etc.).
    pub entity_type: String,
    /// Referenced entity ID.
    pub entity_id: String,
    /// Canonical `rox://kb/<id>` URI when the target is a document.
    pub uri: Option<String>,
    /// Display title of the linked entity.
    pub name: String,
    /// Optional file type if the linked entity is a document.
    pub file_type: Option<String>,
}

/// Ranked related record surfaced in the `See Also` inspector tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSeeAlsoItem {
    /// Related `"Document"."id"`.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Document title.
    pub name: String,
    /// Document file type.
    pub file_type: String,
    /// Group `"Project"."id"` if filed.
    pub group_id: Option<String>,
    /// Group name if filed.
    pub group_name: Option<String>,
    /// Similarity rank in `0.0..=1.0`.
    pub rank: f64,
    /// Shared/record tags.
    pub tags: Vec<KbTag>,
}

/// Full Knowledge Base record detail returned by `GET /kb/v1/records/{id}` and `kb_get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbRecordDetail {
    /// `"Document"."id"`.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Owning KB database ID.
    pub kb_database_id: Uuid,
    /// Group `"Project"."id"` if filed.
    pub group_id: Option<String>,
    /// Group name if filed.
    pub group_name: Option<String>,
    /// Title / filename.
    pub name: String,
    /// Normalized file type.
    pub file_type: String,
    /// Inbox triage state.
    pub inbox_state: InboxState,
    /// Capture source.
    pub capture_source: CaptureSource,
    /// Origin URL when captured from the web.
    pub source_url: Option<String>,
    /// Structured provenance metadata (`png` dimensions, clipper metadata, etc.).
    pub source_meta: serde_json::Value,
    /// Parsed `.eml` headers and body when `file_type == "eml"`.
    pub eml_headers: Option<EmlParsedHeaders>,
    /// Payload size in bytes.
    pub byte_size: i64,
    /// SHA-256 hex digest of captured bytes/text.
    pub content_sha256: Option<String>,
    /// Synchronously extracted plain text.
    pub extracted_text: String,
    /// Applied tags.
    pub tags: Vec<KbTag>,
    /// Accessible entities referencing this record (`Backlinks`).
    pub inbound_links: Vec<KbLink>,
    /// Accessible entities referenced by this record.
    pub outbound_links: Vec<KbLink>,
    /// Top 10 ranked related KB records.
    pub see_also: Vec<KbSeeAlsoItem>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Workspace bootstrap payload returning databases, groups, Smart Groups, and Inbox count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbBootstrapResponse {
    /// Caller's default Universal Inbox database ID.
    pub default_database_id: Uuid,
    /// Count of accessible records currently in `inbox` state.
    pub inbox_count: i64,
    /// Accessible KB databases.
    pub databases: Vec<KbDatabase>,
    /// Accessible KB groups across those databases.
    pub groups: Vec<KbGroup>,
    /// Accessible KB Smart Groups with live batched counts.
    pub smart_groups: Vec<KbSmartGroup>,
}

/// Paginated KB search result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSearchResult {
    /// Matched records ordered by `sort` and `sort_direction`.
    pub items: Vec<KbRecordSummary>,
    /// Total accessible matching count.
    pub total_count: i64,
    /// Opaque offset cursor for the next page, if any.
    pub next_cursor: Option<String>,
}

/// Paginated Smart Group execution result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSmartGroupRunResult {
    /// Executed Smart Group definition.
    pub smart_group: KbSmartGroup,
    /// Matched records ordered per the Smart Group configuration.
    pub items: Vec<KbRecordSummary>,
    /// Total accessible matching count.
    pub total_count: i64,
    /// Opaque offset cursor for the next page, if any.
    pub next_cursor: Option<String>,
}

/// Command to create a new KB database.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreateKbDatabaseCommand {
    /// Display name for the database.
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Optional team UUID to share with.
    #[serde(default)]
    pub team_id: Option<Uuid>,
}

/// Command to create a new Group inside a KB database.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreateKbGroupCommand {
    /// Target KB database ID.
    pub database_id: Uuid,
    /// Optional parent Group `"Project"."id"` (defaults to database root project).
    #[serde(default)]
    pub parent_group_id: Option<String>,
    /// Group name.
    pub name: String,
    /// Optional icon identifier.
    #[serde(default)]
    pub icon: Option<String>,
}

/// Command to capture a new KB record into Inbox or a specific Group.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreateKbRecordCommand {
    /// Existing `"Document"."id"` to wrap as a KB record, if already uploaded.
    #[serde(default)]
    pub document_id: Option<String>,
    /// Record title or filename (e.g., `"notes.md"` or `"Research Paper"`).
    #[serde(default)]
    pub title: Option<String>,
    /// Explicit filename if distinct from title.
    #[serde(default)]
    pub file_name: Option<String>,
    /// Normalized extension (`pdf`, `md`, `png`, `eml`, `txt`, etc.).
    #[serde(default)]
    pub file_type: Option<String>,
    /// Plain-text or Markdown content.
    #[serde(default)]
    pub content: Option<String>,
    /// Raw HTML content (for Web Clipper payloads).
    #[serde(default)]
    pub html: Option<String>,
    /// Base64-encoded binary or text file payload (`pdf`, `png`, `eml`, `md`, `txt`).
    #[serde(default)]
    pub content_base64: Option<String>,
    /// Raw RFC 5322 `.eml` message string (for Mail Forward payloads).
    #[serde(default)]
    pub raw_eml: Option<String>,
    /// Optional Mail Forward subject when sent as structured JSON.
    #[serde(default)]
    pub subject: Option<String>,
    /// Optional Mail Forward sender when sent as structured JSON.
    #[serde(default)]
    pub from: Option<String>,
    /// Optional Mail Forward recipient when sent as structured JSON.
    #[serde(default)]
    pub to: Option<String>,
    /// Origin URL (for Web Clipper payloads).
    #[serde(default)]
    pub source_url: Option<String>,
    /// Capture source channel.
    #[serde(default)]
    pub capture_source: Option<CaptureSource>,
    /// Target KB database ID (defaults to caller's Universal Inbox database).
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Target Group `"Project"."id"` (if omitted, lands in `inbox` state).
    #[serde(default)]
    pub group_id: Option<String>,
    /// Initial tag names to apply immediately.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional 1536-dim embedding vector.
    #[serde(default)]
    pub embedding: Option<Vec<f32>>,
}

/// Command to update, rename, or file/move a KB record.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UpdateKbRecordCommand {
    /// New title / name.
    #[serde(default)]
    pub name: Option<String>,
    /// Destination Group `"Project"."id"` (`Some("")` or explicit null handled via `clear_group`).
    #[serde(default)]
    pub group_id: Option<String>,
    /// Move back to database root / unfiled Inbox when true.
    #[serde(default)]
    pub clear_group: bool,
    /// Updated inbox triage state.
    #[serde(default)]
    pub inbox_state: Option<InboxState>,
    /// Updated text body (re-extracts `@links` and updates `search_tsv`).
    #[serde(default)]
    pub content: Option<String>,
}

/// Command to add or remove tags on a KB record.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UpdateKbRecordTagsCommand {
    /// Tag names to add (auto-created in the selected Tag Set if missing).
    #[serde(default)]
    pub add: Vec<String>,
    /// Tag names to remove (case-insensitive).
    #[serde(default)]
    pub remove: Vec<String>,
    /// Explicit `property_options.id` UUIDs to replace or add.
    #[serde(default)]
    pub set_option_ids: Option<Vec<Uuid>>,
    /// Tag Set scope (`user` by default, or `team`).
    #[serde(default)]
    pub scope: Option<TagScope>,
}

/// Query parameters for `POST /kb/v1/search`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct KbSearchQuery {
    /// Free-text query string.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional KB database scope.
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Optional Group `"Project"."id"` scope.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Optional inbox state filter.
    #[serde(default)]
    pub inbox_state: Option<InboxState>,
    /// Optional normalized file extension filters.
    #[serde(default)]
    pub file_types: Vec<String>,
    /// Optional case-insensitive tag name filters.
    #[serde(default)]
    pub tag_names: Vec<String>,
    /// Optional explicit tag option UUID filters.
    #[serde(default)]
    pub tag_option_ids: Vec<Uuid>,
    /// Sort column.
    #[serde(default)]
    pub sort: Option<KbSortField>,
    /// Sort direction.
    #[serde(default)]
    pub sort_direction: Option<SortDirection>,
    /// Page size (`1..=100`, default `25`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Opaque offset cursor.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Optional 1536-dim query embedding for hybrid cosine rerank.
    #[serde(default)]
    pub query_embedding: Option<Vec<f32>>,
}

/// Command to create a KB Smart Group in `saved_view`.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreateKbSmartGroupCommand {
    /// Display name for the Smart Group.
    pub name: String,
    /// Predicate filters.
    #[serde(default)]
    pub predicate: KbSmartGroupPredicate,
    /// Sort column.
    #[serde(default)]
    pub sort: KbSortField,
    /// Sort direction.
    #[serde(default)]
    pub sort_direction: SortDirection,
    /// Default page size (`1..=100`, default `25`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional team UUID to share with.
    #[serde(default)]
    pub shared_team_id: Option<Uuid>,
}

/// Command to update an existing KB Smart Group.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "inbound", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UpdateKbSmartGroupCommand {
    /// Optional new name.
    #[serde(default)]
    pub name: Option<String>,
    /// Optional replacement predicate.
    #[serde(default)]
    pub predicate: Option<KbSmartGroupPredicate>,
    /// Optional sort column.
    #[serde(default)]
    pub sort: Option<KbSortField>,
    /// Optional sort direction.
    #[serde(default)]
    pub sort_direction: Option<SortDirection>,
    /// Optional limit (`1..=100`).
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Repository output from synchronous payload extraction before DB persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPayload {
    /// Resolved title / filename.
    pub name: String,
    /// Normalized file type extension.
    pub file_type: String,
    /// Extracted plain text indexed in `search_tsv`.
    pub extracted_text: String,
    /// Short preview snippet.
    pub snippet: String,
    /// SHA-256 hex digest of the raw bytes or UTF-8 content.
    pub content_sha256: String,
    /// Raw byte length.
    pub byte_size: i64,
    /// Structured provenance metadata (`eml_headers`, `png_dimensions`, etc.).
    pub source_meta: serde_json::Value,
    /// Document IDs referenced via `<m-document-mention id="...">` or `rox://kb/<id>`.
    pub mentioned_document_ids: Vec<String>,
}
