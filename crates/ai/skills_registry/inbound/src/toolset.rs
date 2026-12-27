//! Direct MCP and agent AI toolset (`skills_list`, `skills_read`, `skills_load`, `skills_unload`).

#[cfg(test)]
mod test;

use std::sync::Arc;

use ai_toolset::{
    AsyncTool, AsyncToolCollection, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations,
    ToolCallError, ToolResult,
};
use async_trait::async_trait;
use bot_id::BotId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use skills_registry_core::{
    models::{
        ListRegisteredSkillsQuery, RegisteredSkillSummary, SessionLoadSkillCommand,
        SessionUnloadSkillCommand, SkillRegistryError, SkillScopeKind, SkillSessionState,
    },
    ports::SkillsRegistryService,
};

/// Service context for standalone Skills MCP / agent tools.
pub struct SkillsRegistryToolContext<S: SkillsRegistryService> {
    /// Standalone Skills domain service.
    pub service: Arc<S>,
    /// Default runtime session ID populated when running inside an agent session.
    pub default_session_id: Option<String>,
}

impl<S: SkillsRegistryService> Clone for SkillsRegistryToolContext<S> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            default_session_id: self.default_session_id.clone(),
        }
    }
}

impl<S: SkillsRegistryService> SkillsRegistryToolContext<S> {
    /// Construct a new Skills registry tool context.
    pub fn new(service: Arc<S>) -> Self {
        Self {
            service,
            default_session_id: None,
        }
    }

    /// Return a copy carrying the active runtime `session_id` as default for `skills.load` and `skills.unload`.
    pub fn with_session_id(mut self, session_id: Option<impl ToString>) -> Self {
        self.default_session_id = session_id.map(|id| id.to_string());
        self
    }

    /// Offer only the skills `actor` may use. Set by the host from its own
    /// session or credential, never from a tool argument.
    #[must_use]
    pub fn with_actor(mut self, actor: BotId) -> Self {
        self.service = Arc::new(self.service.for_bot(actor));
        self
    }

    fn resolve_session_id(&self, explicit: Option<&str>) -> Result<String, ToolCallError> {
        if let Some(id) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            return Ok(id.to_string());
        }
        if let Some(default_id) = self
            .default_session_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(default_id.to_string());
        }
        Err(skills_tool_error(SkillRegistryError::BadRequest(
            "session_id is required when no active runtime session is bound".to_string(),
        )))
    }
}

/// Build the standalone Skills MCP toolset (`skills.list`, `skills.read`, `skills.load`, `skills.unload`).
pub fn skills_registry_toolset<S: SkillsRegistryService>()
-> AsyncToolCollection<SkillsRegistryToolContext<S>> {
    AsyncToolCollection::new()
        .add_tool::<SkillsListTool, SkillsRegistryToolContext<S>>()
        .add_tool::<SkillsReadTool, SkillsRegistryToolContext<S>>()
        .add_tool::<SkillsLoadTool, SkillsRegistryToolContext<S>>()
        .add_tool::<SkillsUnloadTool, SkillsRegistryToolContext<S>>()
}

fn skills_tool_error(error: SkillRegistryError) -> ToolCallError {
    let description = match &error {
        SkillRegistryError::NotFound => "skill not found".to_string(),
        SkillRegistryError::Forbidden(msg)
        | SkillRegistryError::BadRequest(msg)
        | SkillRegistryError::Conflict(msg) => msg.clone(),
        SkillRegistryError::Internal(_) => "internal skills service error".to_string(),
    };
    ToolCallError {
        description,
        internal_error: error.into(),
    }
}

/// List merged starter, personal, team, and extension skills visible to the caller.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "skills_list",
    description = "List merged starter, personal, team, and extension skills with their effective runtime enabled state, latest revision SHA-256 digest, and active bindings count."
)]
pub struct SkillsListTool {
    /// Optional scope filter (`system`, `personal`, `team`, or `extension`).
    #[serde(default)]
    pub scope_kind: Option<SkillScopeKind>,
    /// Return only runtime-enabled skills when `true`.
    #[serde(default)]
    pub enabled_only: Option<bool>,
    /// Optional case-insensitive search substring over title, slug, description, and tags.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional exact lowercase tag filter.
    #[serde(default)]
    pub tag: Option<String>,
}

/// Condensed skill row returned by `skills.list`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpRegisteredSkillItem {
    /// Skill UUID.
    pub id: Uuid,
    /// URL-safe slug.
    pub slug: String,
    /// Ownership scope.
    pub scope_kind: SkillScopeKind,
    /// Skill title.
    pub title: String,
    /// Short description.
    pub description: String,
    /// Tags on this skill.
    pub tags: Vec<String>,
    /// Latest immutable revision UUID.
    pub latest_revision_id: Uuid,
    /// Latest 1-based revision number.
    pub latest_revision_number: i32,
    /// Verified SHA-256 hex digest of the latest revision.
    pub latest_content_sha256: String,
    /// Live runtime enabled toggle state.
    pub enabled: bool,
    /// Number of active target bindings.
    pub active_bindings_count: i64,
    /// Last update timestamp (RFC 3339).
    pub updated_at: String,
}

impl From<RegisteredSkillSummary> for McpRegisteredSkillItem {
    fn from(v: RegisteredSkillSummary) -> Self {
        Self {
            id: v.id,
            slug: v.slug,
            scope_kind: v.scope_kind,
            title: v.title,
            description: v.description,
            tags: v.tags,
            latest_revision_id: v.latest_revision_id,
            latest_revision_number: v.latest_revision_number,
            latest_content_sha256: v.latest_content_sha256,
            enabled: v.enabled,
            active_bindings_count: v.active_bindings_count,
            updated_at: v.updated_at.to_rfc3339(),
        }
    }
}

/// Output for `skills.list`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SkillsListToolResponse {
    /// Visible skills matching the requested filters.
    pub items: Vec<McpRegisteredSkillItem>,
}

impl ToolAnnotated for SkillsListTool {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("skills.list");
}

#[async_trait]
impl<S: SkillsRegistryService> AsyncTool<SkillsRegistryToolContext<S>> for SkillsListTool {
    type Output = SkillsListToolResponse;

    async fn call(
        &self,
        service_context: ServiceContext<SkillsRegistryToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let res = service_context
            .service
            .list_skills(
                request_context.user_id.as_ref(),
                ListRegisteredSkillsQuery {
                    scope_kind: self.scope_kind,
                    enabled_only: self.enabled_only,
                    query: self.query.clone(),
                    tag: self.tag.clone(),
                    team_id: None,
                    include_archived: Some(false),
                },
            )
            .await
            .map_err(skills_tool_error)?;

        Ok(SkillsListToolResponse {
            items: res.items.into_iter().map(Into::into).collect(),
        })
    }
}

/// Read a skill's full markdown instructions and SHA-256 revision metadata by UUID or slug.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "skills_read",
    description = "Read a registered skill by UUID or slug, returning its verified latest markdown instructions, revision number, SHA-256 digest, and runtime enabled state."
)]
pub struct SkillsReadTool {
    /// Registered skill UUID or kebab-case slug (e.g. `research-and-synthesis`).
    pub id_or_slug: String,
}

/// Output for `skills.read`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SkillsReadToolResponse {
    /// Skill UUID.
    pub id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Skill ownership scope.
    pub scope_kind: SkillScopeKind,
    /// Skill title.
    pub title: String,
    /// Short description.
    pub description: String,
    /// Applied tags.
    pub tags: Vec<String>,
    /// Latest revision UUID.
    pub latest_revision_id: Uuid,
    /// Latest 1-based revision number.
    pub latest_revision_number: i32,
    /// Verified 64-character hex SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
    /// Full markdown instructions.
    pub markdown_body: String,
    /// Effective runtime enabled state.
    pub enabled: bool,
}

impl ToolAnnotated for SkillsReadTool {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::read_only("skills.read");
}

#[async_trait]
impl<S: SkillsRegistryService> AsyncTool<SkillsRegistryToolContext<S>> for SkillsReadTool {
    type Output = SkillsReadToolResponse;

    async fn call(
        &self,
        service_context: ServiceContext<SkillsRegistryToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let detail = service_context
            .service
            .get_skill_by_id_or_slug(request_context.user_id.as_ref(), &self.id_or_slug)
            .await
            .map_err(skills_tool_error)?;

        Ok(SkillsReadToolResponse {
            id: detail.id,
            slug: detail.slug,
            scope_kind: detail.scope_kind,
            title: detail.title,
            description: detail.description,
            tags: detail.tags,
            latest_revision_id: detail.latest_revision_id,
            latest_revision_number: detail.latest_revision_number,
            content_sha256: detail.latest_content_sha256,
            markdown_body: detail.latest_markdown_body,
            enabled: detail.enabled,
        })
    }
}

/// Durably load a skill revision into the current or specified runtime session.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "skills_load",
    description = "Durably load a skill revision into the active or specified runtime session journal and return the session's active effective skills."
)]
pub struct SkillsLoadTool {
    /// Optional runtime session ID (defaults to the active agent session when omitted).
    #[serde(default)]
    pub session_id: Option<String>,
    /// Optional skill UUID (provide `skill_id` or `slug`).
    #[serde(default)]
    pub skill_id: Option<Uuid>,
    /// Optional skill slug when `skill_id` is omitted.
    #[serde(default)]
    pub slug: Option<String>,
    /// Optional specific revision UUID to load.
    #[serde(default)]
    pub revision_id: Option<Uuid>,
}

/// Condensed active skill returned in MCP session load/unload responses.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct McpActiveSessionSkill {
    /// Skill UUID.
    pub skill_id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Skill title.
    pub title: String,
    /// Loaded revision UUID.
    pub revision_id: Uuid,
    /// Loaded 1-based revision number.
    pub revision_number: i32,
    /// Verified SHA-256 digest.
    pub content_sha256: String,
    /// Full markdown instructions.
    pub markdown_body: String,
    /// Live runtime enabled flag.
    pub runtime_enabled: bool,
}

/// Output for `skills.load` and `skills.unload`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SkillsSessionToolResponse {
    /// Runtime session ID.
    pub session_id: String,
    /// Active effective skills currently enabled in this session.
    pub effective_skills: Vec<McpActiveSessionSkill>,
    /// Total durable journal events recorded for this session.
    pub journal_events_count: usize,
}

fn to_mcp_session_response(state: SkillSessionState) -> SkillsSessionToolResponse {
    SkillsSessionToolResponse {
        session_id: state.session_id,
        effective_skills: state
            .effective_skills
            .into_iter()
            .map(|s| McpActiveSessionSkill {
                skill_id: s.skill_id,
                slug: s.slug,
                title: s.title,
                revision_id: s.revision_id,
                revision_number: s.revision_number,
                content_sha256: s.content_sha256,
                markdown_body: s.markdown_body,
                runtime_enabled: s.runtime_enabled,
            })
            .collect(),
        journal_events_count: state.journal.len(),
    }
}

impl ToolAnnotated for SkillsLoadTool {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::additive("skills.load");
}

#[async_trait]
impl<S: SkillsRegistryService> AsyncTool<SkillsRegistryToolContext<S>> for SkillsLoadTool {
    type Output = SkillsSessionToolResponse;

    async fn call(
        &self,
        service_context: ServiceContext<SkillsRegistryToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let session_id = service_context.resolve_session_id(self.session_id.as_deref())?;
        let state = service_context
            .service
            .load_session_skill(
                request_context.user_id.as_ref(),
                &session_id,
                SessionLoadSkillCommand {
                    skill_id: self.skill_id,
                    slug: self.slug.clone(),
                    revision_id: self.revision_id,
                },
            )
            .await
            .map_err(skills_tool_error)?;
        Ok(to_mcp_session_response(state))
    }
}

/// Durably unload a skill from the current or specified runtime session.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(
    title = "skills_unload",
    description = "Durably unload a skill from the active or specified runtime session journal and return the remaining active effective skills."
)]
pub struct SkillsUnloadTool {
    /// Optional runtime session ID (defaults to the active agent session when omitted).
    #[serde(default)]
    pub session_id: Option<String>,
    /// Optional skill UUID (provide `skill_id` or `slug`).
    #[serde(default)]
    pub skill_id: Option<Uuid>,
    /// Optional skill slug when `skill_id` is omitted.
    #[serde(default)]
    pub slug: Option<String>,
}

impl ToolAnnotated for SkillsUnloadTool {
    const ANNOTATIONS: ToolAnnotations =
        ToolAnnotations::destructive("skills.unload").with_idempotent();
}

#[async_trait]
impl<S: SkillsRegistryService> AsyncTool<SkillsRegistryToolContext<S>> for SkillsUnloadTool {
    type Output = SkillsSessionToolResponse;

    async fn call(
        &self,
        service_context: ServiceContext<SkillsRegistryToolContext<S>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let session_id = service_context.resolve_session_id(self.session_id.as_deref())?;
        let state = service_context
            .service
            .unload_session_skill(
                request_context.user_id.as_ref(),
                &session_id,
                SessionUnloadSkillCommand {
                    skill_id: self.skill_id,
                    slug: self.slug.clone(),
                },
            )
            .await
            .map_err(skills_tool_error)?;
        Ok(to_mcp_session_response(state))
    }
}
