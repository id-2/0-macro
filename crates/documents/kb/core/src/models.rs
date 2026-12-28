//! Knowledge Base domain models, URI canonicalization, and errors.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Canonical URI scheme prefix for Knowledge Base items.
pub const KB_URI_PREFIX: &str = "rox://kb/";

/// Content-addressed object storage prefix for raw Knowledge Base blobs.
pub const KB_BLOB_KEY_PREFIX: &str = "kb/blobs/";

/// Default pagination limit for KB search and Smart Group runs.
pub const DEFAULT_KB_LIMIT: i64 = 25;

/// Maximum pagination limit for KB search and Smart Group runs.
pub const MAX_KB_LIMIT: i64 = 100;

/// Maximum decoded or UTF-8 payload byte size accepted for synchronous ingest (10 MiB).
pub const MAX_KB_PAYLOAD_BYTES: usize = 10 * 1024 * 1024;

/// Maximum encoded base64 character length accepted for synchronous binary capture.
pub const MAX_KB_BASE64_LEN: usize = 14 * 1024 * 1024;

/// Maximum number of tag names or option IDs allowed in a single tag mutation batch.
pub const MAX_KB_TAG_BATCH: usize = 64;

/// Maximum number of actions allowed on a single KB Smart Rule.
pub const MAX_KB_SMART_RULE_ACTIONS: usize = 16;

/// Shortest interval between runs of a `scheduled` Smart Rule, in minutes.
pub const MIN_KB_SMART_RULE_INTERVAL_MINUTES: i32 = 15;

/// Longest interval between runs of a `scheduled` Smart Rule (30 days), in minutes.
pub const MAX_KB_SMART_RULE_INTERVAL_MINUTES: i32 = 43_200;

/// Expected vector dimensionality for KB embeddings.
pub const KB_EMBEDDING_DIMS: usize = 1536;

/// Kind discriminator stored inside `saved_view.config`.
pub const KB_SMART_GROUP_KIND: &str = "kb_smart_group";

/// Build the canonical `rox://kb/<document_id>` URI for a KB record.
pub fn kb_record_uri(document_id: &str) -> String {
    format!("{KB_URI_PREFIX}{document_id}")
}

/// Build the content-addressed `kb/blobs/<sha256>` storage key for a raw KB file blob.
pub fn kb_blob_key(sha256_hex: &str) -> String {
    format!("{KB_BLOB_KEY_PREFIX}{sha256_hex}")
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

    if lower.starts_with(KB_URI_PREFIX) {
        let rest = &trimmed[KB_URI_PREFIX.len()..];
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
    /// Target record, group, database, smart group, or smart rule was not found or not accessible.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum TagScope {
    /// Caller's personal Tag Set.
    User,
    /// Caller's team Tag Set.
    Team,
}

/// Sort column for KB search and Smart Group execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum KbSortDirection {
    /// Ascending order.
    Asc,
    /// Descending order.
    #[default]
    Desc,
}

/// A tag applied to a KB record via `properties` Tag Sets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbTag {
    /// `property_options.id`.
    pub option_id: Uuid,
    /// Human-readable tag name (`property_options.string_value`).
    pub name: String,
    /// Optional hex color (`#RRGGBB`).
    pub color: Option<String>,
}

/// Database-wide tag entry with live record count for sidebar navigation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbTagCount {
    /// Representative `property_options.id`.
    pub option_id: Uuid,
    /// Human-readable tag name.
    pub name: String,
    /// Optional hex color (`#RRGGBB`).
    pub color: Option<String>,
    /// Number of accessible non-deleted KB records carrying this tag in scope.
    pub record_count: i64,
}

/// A Knowledge Base container backed by a root `"Project"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
    /// Count of non-deleted KB records currently filed or replicated in this group.
    pub record_count: i64,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Filter predicate stored inside a KB Smart Group (`saved_view.config`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
    pub sort_direction: KbSortDirection,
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
            sort_direction: KbSortDirection::Desc,
            limit: DEFAULT_KB_LIMIT,
        }
    }
}

/// A saved Smart Group backed by `public.saved_view`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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

/// Trigger lifecycle event for a KB Smart Rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum KbSmartRuleTrigger {
    /// Evaluated automatically when a record is imported or captured into the database.
    OnImport,
    /// Evaluated automatically when tags are modified on a record in the database.
    OnTag,
    /// Run across the database every `scheduleIntervalMinutes` as the rule's creator.
    Scheduled,
    /// Evaluated only when explicitly executed via Run Rule.
    Manual,
}

impl KbSmartRuleTrigger {
    /// Database string representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnImport => "on_import",
            Self::OnTag => "on_tag",
            Self::Scheduled => "scheduled",
            Self::Manual => "manual",
        }
    }

    /// Parse from database string representation.
    pub fn parse(value: &str) -> Result<Self, KbError> {
        match value {
            "on_import" => Ok(Self::OnImport),
            "on_tag" => Ok(Self::OnTag),
            "scheduled" => Ok(Self::Scheduled),
            "manual" => Ok(Self::Manual),
            other => Err(KbError::BadRequest(format!(
                "invalid smart rule triggerKind: {other}"
            ))),
        }
    }
}

/// Resolve the run interval a Smart Rule stores for `trigger`.
///
/// `requested` is the interval the caller sent; `stored` is the rule's current
/// interval on update. A `scheduled` rule needs an interval in
/// `MIN_KB_SMART_RULE_INTERVAL_MINUTES..=MAX_KB_SMART_RULE_INTERVAL_MINUTES`;
/// any other trigger keeps none, and sending one with it is rejected.
pub fn resolve_smart_rule_interval(
    trigger: KbSmartRuleTrigger,
    requested: Option<i32>,
    stored: Option<i32>,
) -> Result<Option<i32>, KbError> {
    if trigger != KbSmartRuleTrigger::Scheduled {
        return match requested {
            Some(_) => Err(KbError::BadRequest(
                "scheduleIntervalMinutes is only allowed on scheduled smart rules".into(),
            )),
            None => Ok(None),
        };
    }
    let interval = requested.or(stored).ok_or_else(|| {
        KbError::BadRequest("scheduled smart rules require scheduleIntervalMinutes".into())
    })?;
    if !(MIN_KB_SMART_RULE_INTERVAL_MINUTES..=MAX_KB_SMART_RULE_INTERVAL_MINUTES)
        .contains(&interval)
    {
        return Err(KbError::BadRequest(format!(
            "scheduleIntervalMinutes must be between {MIN_KB_SMART_RULE_INTERVAL_MINUTES} and {MAX_KB_SMART_RULE_INTERVAL_MINUTES}"
        )));
    }
    Ok(Some(interval))
}

/// An automated action executed by a KB Smart Rule on matching records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KbSmartRuleAction {
    /// Apply one or more tags to the matching record.
    #[serde(rename_all = "camelCase")]
    AddTags {
        /// Tag names to add.
        tags: Vec<String>,
    },
    /// Replicate the matching record into an additional Group in the same database.
    #[serde(rename_all = "camelCase")]
    ReplicateToGroup {
        /// Target Group `"Project"."id"`.
        group_id: String,
    },
    /// Move the matching record into a primary Group in the database (`filed`).
    #[serde(rename_all = "camelCase")]
    MoveToGroup {
        /// Target Group `"Project"."id"`.
        group_id: String,
    },
    /// Start a routine once per rule run that matched one or more records. The
    /// routine runs as the rule's creator, who must own it.
    #[serde(rename_all = "camelCase")]
    RunRoutine {
        /// Routine (scheduled action) ID.
        routine_id: Uuid,
    },
}

/// A persisted Smart Rule automating tagging, replication, and filing inside a KB database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbSmartRule {
    /// `kb_smart_rules.id` (UUIDv7).
    pub id: Uuid,
    /// Owning `kb_databases.id`.
    pub database_id: Uuid,
    /// Rule display name.
    pub name: String,
    /// Whether automatic triggers (`on_import`, `on_tag`, `scheduled`) evaluate this rule.
    pub enabled: bool,
    /// Trigger event.
    pub trigger_kind: KbSmartRuleTrigger,
    /// Minutes between runs of a `scheduled` rule; `None` for every other trigger.
    pub schedule_interval_minutes: Option<i32>,
    /// When an enabled `scheduled` rule runs next.
    pub next_run_at: Option<DateTime<Utc>>,
    /// When a `scheduled` rule last ran.
    pub last_run_at: Option<DateTime<Utc>>,
    /// Filter query (`tag:...`, `type:...`, `state:...`, and keyword terms).
    pub filter_query: String,
    /// Ordered actions executed when a record matches `filter_query`.
    pub actions: Vec<KbSmartRuleAction>,
    /// Creator user ID.
    pub created_by: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp.
    pub updated_at: DateTime<Utc>,
}

impl KbSmartRule {
    /// The routines the rule starts, in action order.
    pub fn routine_ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.actions.iter().filter_map(|action| match action {
            KbSmartRuleAction::RunRoutine { routine_id } => Some(*routine_id),
            _ => None,
        })
    }

    /// Whether changing this rule to `next` decides what is done as its creator: `next`
    /// starts a routine or runs on a schedule, both with the creator's access, and is
    /// switched on or has another trigger, schedule, filter or set of actions. Only the
    /// creator may.
    pub fn redirects_creator_access(&self, next: &Self) -> bool {
        (next.routine_ids().next().is_some() || next.trigger_kind == KbSmartRuleTrigger::Scheduled)
            && ((next.enabled && !self.enabled)
                || next.trigger_kind != self.trigger_kind
                || next.schedule_interval_minutes != self.schedule_interval_minutes
                || next.filter_query != self.filter_query
                || next.actions != self.actions)
    }
}

/// Execution summary returned after manually running a KB Smart Rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbSmartRuleRunResult {
    /// Executed Smart Rule definition.
    pub rule: KbSmartRule,
    /// Count of accessible records in the database that matched `filter_query`.
    pub matched_count: i64,
    /// IDs of records on which rule actions were applied.
    pub modified_record_ids: Vec<String>,
    /// Routines this run started through `run_routine` actions.
    #[serde(default)]
    pub started_routine_ids: Vec<Uuid>,
    /// Routines this run could not start; the record actions still applied.
    #[serde(default)]
    pub failed_routine_ids: Vec<Uuid>,
}

/// What a Smart Rule run did to the records of its database.
#[derive(Debug)]
pub struct KbSmartRuleRun {
    /// Records it matched and changed. They keep their changes when it failed.
    pub result: KbSmartRuleRunResult,
    /// Why some records were not handled.
    pub error: Option<KbError>,
}

/// Rules an `on_import` or `on_tag` trigger evaluated against one record.
#[derive(Debug, Clone, Default)]
pub struct KbTriggeredSmartRules {
    /// Whether any rule action changed the record.
    pub modified: bool,
    /// Rules whose filter matched the record, in evaluation order.
    pub matched_rules: Vec<KbSmartRule>,
}

/// Condensed KB record row returned in search, Inbox, and Smart Group lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbRecordSummary {
    /// `"Document"."id"`.
    pub id: String,
    /// Canonical item link (`rox://kb/<id>`).
    pub uri: String,
    /// Owning KB database ID.
    pub kb_database_id: Uuid,
    /// Current primary Group `"Project"."id"` when filed.
    pub group_id: Option<String>,
    /// Current primary Group name.
    pub group_name: Option<String>,
    /// Secondary Group `"Project"."id"`s where this record is replicated.
    #[serde(default)]
    pub replicant_group_ids: Vec<String>,
    /// True when this record has one or more Replicant group memberships.
    #[serde(default)]
    pub is_replicant: bool,
    /// Record title / filename.
    pub name: String,
    /// Normalized file extension (`pdf`, `md`, `png`, `eml`, `txt`, etc.).
    pub file_type: String,
    /// Detected or supplied MIME type (`application/pdf`, `image/png`, `text/markdown`, etc.).
    #[serde(default)]
    pub mime_type: Option<String>,
    /// True when the raw file blob is stored in object storage and retrievable via `/blob`.
    #[serde(default)]
    pub uploaded: bool,
    /// Content-addressed blob location (`kb/blobs/<sha256>`) when `uploaded` is true.
    #[serde(default)]
    pub content_location: Option<String>,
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbRecordDetail {
    /// `"Document"."id"`.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Owning KB database ID.
    pub kb_database_id: Uuid,
    /// Primary Group `"Project"."id"` if filed.
    pub group_id: Option<String>,
    /// Primary Group name if filed.
    pub group_name: Option<String>,
    /// Secondary Group `"Project"."id"`s where this record is replicated.
    #[serde(default)]
    pub replicant_group_ids: Vec<String>,
    /// True when this record has one or more Replicant group memberships.
    #[serde(default)]
    pub is_replicant: bool,
    /// Title / filename.
    pub name: String,
    /// Normalized file type.
    pub file_type: String,
    /// Detected or supplied MIME type.
    #[serde(default)]
    pub mime_type: Option<String>,
    /// True when the raw file blob is stored in object storage and retrievable via `/blob`.
    #[serde(default)]
    pub uploaded: bool,
    /// Content-addressed blob location (`kb/blobs/<sha256>`) when `uploaded` is true.
    #[serde(default)]
    pub content_location: Option<String>,
    /// Inbox triage state.
    pub inbox_state: InboxState,
    /// Capture source.
    pub capture_source: CaptureSource,
    /// Origin URL when captured from the web.
    pub source_url: Option<String>,
    /// Document object (block) this record quotes, for its permanent link. Absent when the block
    /// is gone or the caller cannot view the document that holds it.
    #[serde(default)]
    pub source_object_id: Option<Uuid>,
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

/// Metadata stored in Postgres needed to resolve a record's raw blob from [`super::ports::KbBlobStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KbRecordBlobMeta {
    /// Document ID.
    pub document_id: String,
    /// Filename / record title.
    pub file_name: String,
    /// Normalized file type extension.
    pub file_type: String,
    /// MIME type (`application/pdf`, `image/png`, etc.).
    pub mime_type: String,
    /// Content-addressed storage key (`kb/blobs/<sha256>`), if uploaded.
    pub content_location: Option<String>,
    /// SHA-256 hex digest.
    pub content_sha256: Option<String>,
}

/// Raw file blob payload returned by `GET /kb/v1/records/{id}/blob`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KbBlobPayload {
    /// Raw file bytes.
    pub bytes: Vec<u8>,
    /// MIME content type.
    pub mime_type: String,
    /// Suggested download filename.
    pub file_name: String,
    /// Content-addressed SHA-256 hex digest.
    pub content_sha256: Option<String>,
}

/// A candidate destination Group ranked by KB Classify.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbClassifyGroupSuggestion {
    /// Candidate Group `"Project"."id"`.
    pub group_id: String,
    /// Candidate Group display name.
    pub group_name: String,
    /// Similarity / confidence score in `0.0..=1.0`.
    pub score: f64,
    /// Signals contributing to this recommendation (`vector_similarity`, `lexical_overlap`, `tag_overlap`, `group_name_match`).
    pub reasons: Vec<String>,
}

/// A candidate Tag ranked by KB Classify.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbClassifyTagSuggestion {
    /// Existing `property_options.id`, when present in an accessible Tag Set.
    pub option_id: Option<Uuid>,
    /// Tag display name.
    pub name: String,
    /// Optional hex color.
    pub color: Option<String>,
    /// Similarity / confidence score in `0.0..=1.0`.
    pub score: f64,
}

/// Ranked auto-filing recommendations returned by `POST /kb/v1/records/{id}/classify`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KbClassifyResponse {
    /// Classified record ID.
    pub record_id: String,
    /// Top ranked destination Groups in the record's KB database.
    pub suggested_groups: Vec<KbClassifyGroupSuggestion>,
    /// Top ranked Tags not yet applied to the record.
    pub suggested_tags: Vec<KbClassifyTagSuggestion>,
}

/// Workspace bootstrap payload returning databases, groups, Smart Groups, and Inbox count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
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
#[derive(Debug, Clone, Default, Deserialize, utoipa::ToSchema)]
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
    /// Registered document object (block) this record quotes. The caller must be able to view the
    /// document that holds it.
    #[serde(default)]
    pub source_object_id: Option<Uuid>,
}

/// Command to update, rename, or file/move a KB record.
#[derive(Debug, Clone, Default, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKbRecordCommand {
    /// New title / name.
    #[serde(default)]
    pub name: Option<String>,
    /// Destination Group `"Project"."id"` to file or move the record into (use `clearGroup: true` to return to unfiled Inbox).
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
#[derive(Debug, Clone, Default, Deserialize, utoipa::ToSchema)]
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

/// Command to replicate a KB record into another Group inside the same KB database.
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateKbReplicantCommand {
    /// Target Group `"Project"."id"` within the record's KB database.
    pub group_id: String,
}

/// Query parameters for `POST /kb/v1/search`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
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
    /// `true` finds only quote cards, the records saved from a document's block;
    /// `false` leaves them out.
    #[serde(default)]
    pub quotes: Option<bool>,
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
    pub sort_direction: Option<KbSortDirection>,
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
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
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
    pub sort_direction: KbSortDirection,
    /// Default page size (`1..=100`, default `25`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional team UUID to share with.
    #[serde(default)]
    pub shared_team_id: Option<Uuid>,
}

/// Command to update an existing KB Smart Group.
#[derive(Debug, Clone, Default, Deserialize, utoipa::ToSchema)]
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
    pub sort_direction: Option<KbSortDirection>,
    /// Optional limit (`1..=100`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional expected revision for optimistic concurrency control.
    #[serde(default)]
    pub revision: Option<i64>,
}

/// Command to create an automated KB Smart Rule inside a KB database.
#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateKbSmartRuleCommand {
    /// Target KB database UUID.
    pub database_id: Uuid,
    /// Display name for the Smart Rule.
    pub name: String,
    /// Whether the rule is active for automatic triggers (`true` by default).
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Lifecycle trigger (`on_import`, `on_tag`, `scheduled`, or `manual`).
    pub trigger_kind: KbSmartRuleTrigger,
    /// Minutes between runs; required for `scheduled` and rejected otherwise.
    #[serde(default)]
    pub schedule_interval_minutes: Option<i32>,
    /// Filter query expression matching records in `database_id`.
    #[serde(default)]
    pub filter_query: String,
    /// Actions executed on matching records.
    pub actions: Vec<KbSmartRuleAction>,
}

const fn default_enabled() -> bool {
    true
}

/// Command to update an existing KB Smart Rule.
#[derive(Debug, Clone, Default, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateKbSmartRuleCommand {
    /// Optional replacement display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Optional enabled toggle.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Optional replacement trigger kind.
    #[serde(default)]
    pub trigger_kind: Option<KbSmartRuleTrigger>,
    /// Optional replacement run interval for a `scheduled` rule.
    #[serde(default)]
    pub schedule_interval_minutes: Option<i32>,
    /// Optional replacement filter query.
    #[serde(default)]
    pub filter_query: Option<String>,
    /// Optional replacement action list.
    #[serde(default)]
    pub actions: Option<Vec<KbSmartRuleAction>>,
}

/// Repository output from synchronous payload extraction before DB persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPayload {
    /// Resolved title / filename.
    pub name: String,
    /// Normalized file type extension.
    pub file_type: String,
    /// Resolved MIME type (`application/pdf`, `image/png`, `text/markdown`, etc.).
    pub mime_type: String,
    /// Raw file or text bytes to persist in content-addressed blob storage when non-empty.
    pub raw_bytes: Vec<u8>,
    /// Content-addressed blob location (`kb/blobs/<sha256>`) when `uploaded` is true.
    pub content_location: Option<String>,
    /// True when `raw_bytes` was uploaded to [`super::ports::KbBlobStore`].
    pub uploaded: bool,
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
