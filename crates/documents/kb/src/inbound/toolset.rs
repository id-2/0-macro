//! Direct MCP AI toolset (`kb_search`, `kb_get`, `kb_create`, `kb_tag`, `kb_smartgroup_run`).

#[cfg(test)]
mod test;

use std::sync::Arc;

use ai_toolset::{
    AsyncTool, AsyncToolCollection, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations,
    ToolCallError, ToolResult,
};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    models::{
        CaptureSource, CreateKbRecordCommand, InboxState, KbError, KbLink, KbSearchQuery,
        KbSeeAlsoItem, KbSortField, KbTag, SortDirection, TagScope, UpdateKbRecordTagsCommand,
    },
    ports::KbService,
};

/// Service context for Knowledge Base AI / MCP tools.
pub struct KbToolContext<S: KbService> {
    /// Knowledge Base domain service.
    pub service: Arc<S>,
}

impl<S: KbService> Clone for KbToolContext<S> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
        }
    }
}

impl<S: KbService> KbToolContext<S> {
    /// Construct a Knowledge Base tool context.
    pub fn new(service: Arc<S>) -> Self {
        Self { service }
    }
}

/// Build the Knowledge Base MCP toolset.
pub fn kb_toolset<S: KbService>() -> AsyncToolCollection<KbToolContext<S>> {
    AsyncToolCollection::new()
        .add_tool::<KbSearch, KbToolContext<S>>()
        .add_tool::<KbGet, KbToolContext<S>>()
        .add_tool::<KbCreate, KbToolContext<S>>()
        .add_tool::<KbTagTool, KbToolContext<S>>()
        .add_tool::<KbSmartgroupRun, KbToolContext<S>>()
}

fn kb_tool_error(error: KbError) -> ToolCallError {
    let description = match &error {
        KbError::NotFound => "knowledge base item not found".to_string(),
        KbError::Unauthorized => "unauthorized knowledge base operation".to_string(),
        KbError::BadRequest(msg) | KbError::Conflict(msg) => msg.clone(),
        KbError::Internal(_) => "internal knowledge base error".to_string(),
    };
    ToolCallError {
        description,
        internal_error: error.into(),
    }
}

/// Search accessible Knowledge Base records.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "kb_search",
    description = "Search Knowledge Base records by full-text query, database, group, inbox state, file types, or tags, returning hits ordered with an explicit rank score."
)]
pub struct KbSearch {
    /// Optional full-text search query.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional KB database UUID.
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Optional Group Project ID.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Optional inbox state (`inbox`, `filed`, or `archived`).
    #[serde(default)]
    pub inbox_state: Option<InboxState>,
    /// Optional file extension filters (e.g. `["pdf", "md"]`).
    #[serde(default)]
    pub file_types: Vec<String>,
    /// Optional case-insensitive tag names (e.g. `["research"]`).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional sort column (`rank`, `updated_at`, `created_at`, `name`).
    #[serde(default)]
    pub sort: Option<KbSortField>,
    /// Page size (`1..=100`, default `25`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional pagination cursor.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Condensed item row returned by MCP `kb_search` and `kb_smartgroup_run`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpKbSearchItem {
    /// Document ID.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Record title / filename.
    pub name: String,
    /// File extension.
    pub file_type: String,
    /// Explicit relevance rank (`0.0..=1.0`).
    pub rank: f64,
    /// Text preview snippet.
    pub snippet: String,
    /// Applied tags.
    pub tags: Vec<McpKbTag>,
    /// Group Project ID if filed.
    pub group_id: Option<String>,
    /// Update timestamp (RFC 3339).
    pub updated_at: String,
}

/// Tag summary in MCP tool output.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpKbTag {
    /// Tag option UUID.
    pub option_id: Uuid,
    /// Tag name.
    pub name: String,
    /// Optional hex color.
    pub color: Option<String>,
}

impl From<KbTag> for McpKbTag {
    fn from(value: KbTag) -> Self {
        Self {
            option_id: value.option_id,
            name: value.name,
            color: value.color,
        }
    }
}

/// Output for `kb_search`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct KbSearchResponse {
    /// Matched KB items.
    pub items: Vec<McpKbSearchItem>,
    /// Total accessible matching count.
    pub total_count: i64,
    /// Cursor for the next page, if any.
    pub next_cursor: Option<String>,
}

impl ToolAnnotated for KbSearch {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("kb.search");
}

#[async_trait]
impl<S: KbService> AsyncTool<KbToolContext<S>> for KbSearch {
    type Output = KbSearchResponse;

    #[tracing::instrument(skip_all, fields(user_id=?request_context.user_id), err)]
    async fn call(
        &self,
        service_context: ServiceContext<KbToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let res = service_context
            .service
            .search(
                request_context.user_id.as_ref(),
                KbSearchQuery {
                    query: self.query.clone(),
                    database_id: self.database_id,
                    group_id: self.group_id.clone(),
                    inbox_state: self.inbox_state,
                    file_types: self.file_types.clone(),
                    tag_names: self.tags.clone(),
                    tag_option_ids: vec![],
                    sort: self.sort,
                    sort_direction: Some(SortDirection::Desc),
                    limit: self.limit,
                    cursor: self.cursor.clone(),
                    query_embedding: None,
                },
            )
            .await
            .map_err(kb_tool_error)?;

        Ok(KbSearchResponse {
            items: res
                .items
                .into_iter()
                .map(|i| McpKbSearchItem {
                    id: i.id,
                    uri: i.uri,
                    name: i.name,
                    file_type: i.file_type,
                    rank: i.rank,
                    snippet: i.snippet,
                    tags: i.tags.into_iter().map(Into::into).collect(),
                    group_id: i.group_id,
                    updated_at: i.updated_at.to_rfc3339(),
                })
                .collect(),
            total_count: res.total_count,
            next_cursor: res.next_cursor,
        })
    }
}

/// Fetch a single Knowledge Base record by ID or canonical `rox://kb/<id>` URI.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "kb_get",
    description = "Fetch a Knowledge Base record by document ID or canonical rox://kb/<id> URI, including extracted text, tags, bidirectional @links, and ranked See Also suggestions."
)]
pub struct KbGet {
    /// Document ID or `rox://kb/<id>` URI.
    pub id: String,
}

/// Link representation in MCP `kb_get` output.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpKbLink {
    /// Linked entity type.
    pub entity_type: String,
    /// Linked entity ID.
    pub entity_id: String,
    /// Canonical `rox://kb/<id>` URI when the entity is a document.
    pub uri: Option<String>,
    /// Display title.
    pub name: String,
    /// Optional file extension.
    pub file_type: Option<String>,
}

impl From<KbLink> for McpKbLink {
    fn from(value: KbLink) -> Self {
        Self {
            entity_type: value.entity_type,
            entity_id: value.entity_id,
            uri: value.uri,
            name: value.name,
            file_type: value.file_type,
        }
    }
}

/// Ranked related record in MCP `kb_get` output.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpKbSeeAlso {
    /// Document ID.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Record title.
    pub name: String,
    /// File extension.
    pub file_type: String,
    /// Similarity rank (`0.0..=1.0`).
    pub rank: f64,
}

impl From<KbSeeAlsoItem> for McpKbSeeAlso {
    fn from(value: KbSeeAlsoItem) -> Self {
        Self {
            id: value.id,
            uri: value.uri,
            name: value.name,
            file_type: value.file_type,
            rank: value.rank,
        }
    }
}

/// Output for `kb_get`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct KbGetResponse {
    /// Document ID.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Record title / filename.
    pub name: String,
    /// File extension.
    pub file_type: String,
    /// Inbox triage state.
    pub inbox_state: InboxState,
    /// Capture source.
    pub capture_source: CaptureSource,
    /// Optional origin URL.
    pub source_url: Option<String>,
    /// Byte size.
    pub byte_size: i64,
    /// Extracted plain text.
    pub extracted_text: String,
    /// Applied tags.
    pub tags: Vec<McpKbTag>,
    /// Accessible inbound `@links` (`Backlinks`).
    pub inbound_links: Vec<McpKbLink>,
    /// Accessible outbound `@links`.
    pub outbound_links: Vec<McpKbLink>,
    /// Ranked related records.
    pub see_also: Vec<McpKbSeeAlso>,
}

impl ToolAnnotated for KbGet {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("kb.get");
}

#[async_trait]
impl<S: KbService> AsyncTool<KbToolContext<S>> for KbGet {
    type Output = KbGetResponse;

    #[tracing::instrument(skip_all, fields(user_id=?request_context.user_id, id=%self.id), err)]
    async fn call(
        &self,
        service_context: ServiceContext<KbToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let detail = service_context
            .service
            .get_record(request_context.user_id.as_ref(), &self.id)
            .await
            .map_err(kb_tool_error)?;

        Ok(KbGetResponse {
            id: detail.id,
            uri: detail.uri,
            name: detail.name,
            file_type: detail.file_type,
            inbox_state: detail.inbox_state,
            capture_source: detail.capture_source,
            source_url: detail.source_url,
            byte_size: detail.byte_size,
            extracted_text: detail.extracted_text,
            tags: detail.tags.into_iter().map(Into::into).collect(),
            inbound_links: detail.inbound_links.into_iter().map(Into::into).collect(),
            outbound_links: detail.outbound_links.into_iter().map(Into::into).collect(),
            see_also: detail.see_also.into_iter().map(Into::into).collect(),
        })
    }
}

/// Capture a new Knowledge Base record into Inbox or a Group.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "kb_create",
    description = "Capture a note, document, web clip, or email into the caller's Knowledge Base Inbox or specified Group."
)]
pub struct KbCreate {
    /// Record title or filename.
    pub title: String,
    /// Plain-text, Markdown, or `.eml` content.
    #[serde(default)]
    pub content: Option<String>,
    /// File extension (`md`, `txt`, `eml`, `pdf`, `png`).
    #[serde(default)]
    pub file_type: Option<String>,
    /// Optional base64-encoded binary content.
    #[serde(default)]
    pub content_base64: Option<String>,
    /// Optional origin URL.
    #[serde(default)]
    pub source_url: Option<String>,
    /// Optional capture source.
    #[serde(default)]
    pub capture_source: Option<CaptureSource>,
    /// Optional target KB database UUID.
    #[serde(default)]
    pub database_id: Option<Uuid>,
    /// Optional target Group Project ID.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Optional tag names to apply on creation.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Output for `kb_create`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct KbCreateResponse {
    /// Created Document ID.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Record title / filename.
    pub name: String,
    /// File extension.
    pub file_type: String,
    /// Inbox triage state.
    pub inbox_state: InboxState,
    /// Owning KB database UUID.
    pub database_id: Uuid,
    /// Group Project ID if filed.
    pub group_id: Option<String>,
}

impl ToolAnnotated for KbCreate {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::additive("kb.create");
}

#[async_trait]
impl<S: KbService> AsyncTool<KbToolContext<S>> for KbCreate {
    type Output = KbCreateResponse;

    #[tracing::instrument(skip_all, fields(user_id=?request_context.user_id), err)]
    async fn call(
        &self,
        service_context: ServiceContext<KbToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let summary = service_context
            .service
            .create_record(
                request_context.user_id.as_ref(),
                CreateKbRecordCommand {
                    document_id: None,
                    title: Some(self.title.clone()),
                    file_name: None,
                    file_type: self.file_type.clone(),
                    content: self.content.clone(),
                    html: None,
                    content_base64: self.content_base64.clone(),
                    raw_eml: None,
                    subject: None,
                    from: None,
                    to: None,
                    source_url: self.source_url.clone(),
                    capture_source: Some(self.capture_source.unwrap_or(CaptureSource::Mcp)),
                    database_id: self.database_id,
                    group_id: self.group_id.clone(),
                    tags: self.tags.clone(),
                    embedding: None,
                },
            )
            .await
            .map_err(kb_tool_error)?;

        Ok(KbCreateResponse {
            id: summary.id,
            uri: summary.uri,
            name: summary.name,
            file_type: summary.file_type,
            inbox_state: summary.inbox_state,
            database_id: summary.kb_database_id,
            group_id: summary.group_id,
        })
    }
}

/// Add or remove tags on a Knowledge Base record.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "kb_tag",
    description = "Add or remove tags on a Knowledge Base record using personal or team Tag Sets."
)]
pub struct KbTagTool {
    /// Document ID or `rox://kb/<id>` URI.
    pub id: String,
    /// Tag names to add.
    #[serde(default)]
    pub add: Vec<String>,
    /// Tag names to remove.
    #[serde(default)]
    pub remove: Vec<String>,
    /// Tag Set scope (`user` or `team`).
    #[serde(default)]
    pub scope: Option<TagScope>,
}

/// Output for `kb_tag`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct KbTagResponse {
    /// Document ID.
    pub id: String,
    /// Canonical `rox://kb/<id>` URI.
    pub uri: String,
    /// Updated tags on the record.
    pub tags: Vec<McpKbTag>,
}

impl ToolAnnotated for KbTagTool {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::destructive("kb.tag").with_idempotent();
}

#[async_trait]
impl<S: KbService> AsyncTool<KbToolContext<S>> for KbTagTool {
    type Output = KbTagResponse;

    #[tracing::instrument(skip_all, fields(user_id=?request_context.user_id, id=%self.id), err)]
    async fn call(
        &self,
        service_context: ServiceContext<KbToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let canonical_id =
            crate::domain::models::parse_kb_record_id(&self.id).map_err(kb_tool_error)?;
        let tags = service_context
            .service
            .update_record_tags(
                request_context.user_id.as_ref(),
                &canonical_id,
                UpdateKbRecordTagsCommand {
                    add: self.add.clone(),
                    remove: self.remove.clone(),
                    set_option_ids: None,
                    scope: self.scope,
                },
            )
            .await
            .map_err(kb_tool_error)?;

        Ok(KbTagResponse {
            uri: crate::domain::models::kb_record_uri(&canonical_id),
            id: canonical_id,
            tags: tags.into_iter().map(Into::into).collect(),
        })
    }
}

/// Execute a saved Knowledge Base Smart Group.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "kb_smartgroup_run",
    description = "Execute a saved Knowledge Base Smart Group and return matching records ordered with explicit rank."
)]
pub struct KbSmartgroupRun {
    /// Smart Group UUID.
    pub id: Uuid,
    /// Page size (`1..=100`, default `25`).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Optional pagination cursor.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Smart Group summary header in MCP `kb_smartgroup_run` output.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpSmartGroupSummary {
    /// Smart Group UUID.
    pub id: Uuid,
    /// Smart Group name.
    pub name: String,
}

/// Output for `kb_smartgroup_run`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct KbSmartgroupRunResponse {
    /// Executed Smart Group metadata.
    pub smart_group: McpSmartGroupSummary,
    /// Matched items.
    pub items: Vec<McpKbSearchItem>,
    /// Total accessible matching count.
    pub total_count: i64,
    /// Cursor for the next page, if any.
    pub next_cursor: Option<String>,
}

impl ToolAnnotated for KbSmartgroupRun {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("kb.smartgroup.run");
}

#[async_trait]
impl<S: KbService> AsyncTool<KbToolContext<S>> for KbSmartgroupRun {
    type Output = KbSmartgroupRunResponse;

    #[tracing::instrument(skip_all, fields(user_id=?request_context.user_id, smart_group_id=%self.id), err)]
    async fn call(
        &self,
        service_context: ServiceContext<KbToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let res = service_context
            .service
            .run_smart_group(
                request_context.user_id.as_ref(),
                self.id,
                self.limit,
                self.cursor.as_deref(),
            )
            .await
            .map_err(kb_tool_error)?;

        Ok(KbSmartgroupRunResponse {
            smart_group: McpSmartGroupSummary {
                id: res.smart_group.id,
                name: res.smart_group.name,
            },
            items: res
                .items
                .into_iter()
                .map(|i| McpKbSearchItem {
                    id: i.id,
                    uri: i.uri,
                    name: i.name,
                    file_type: i.file_type,
                    rank: i.rank,
                    snippet: i.snippet,
                    tags: i.tags.into_iter().map(Into::into).collect(),
                    group_id: i.group_id,
                    updated_at: i.updated_at.to_rfc3339(),
                })
                .collect(),
            total_count: res.total_count,
            next_cursor: res.next_cursor,
        })
    }
}
