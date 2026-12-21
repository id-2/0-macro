//! Domain models, SHA-256 verification helpers, and errors for the standalone Skills service.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Maximum UTF-8 byte length for a skill markdown body (256 KiB).
pub const MAX_SKILL_MARKDOWN_BYTES: usize = 256 * 1024;

/// Maximum number of tags allowed on a single skill.
pub const MAX_SKILL_TAGS: usize = 24;

/// Maximum character length for a skill title.
pub const MAX_SKILL_TITLE_CHARS: usize = 200;

/// Maximum character length for a skill description.
pub const MAX_SKILL_DESCRIPTION_CHARS: usize = 2000;

/// Maximum character length for a skill slug.
pub const MAX_SKILL_SLUG_CHARS: usize = 128;

/// Ownership and visibility scope for a registered skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SkillScopeKind {
    /// Built-in first-party starter skill visible to every user.
    System,
    /// Private skill owned by a single user.
    Personal,
    /// Shared skill owned by a workspace team.
    Team,
    /// Skill contributed by an installed extension package.
    Extension,
}

impl SkillScopeKind {
    /// Canonical lowercase database token.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Personal => "personal",
            Self::Team => "team",
            Self::Extension => "extension",
        }
    }

    /// Parse a database scope token.
    pub fn parse_db(raw: &str) -> Result<Self, SkillRegistryError> {
        match raw {
            "system" => Ok(Self::System),
            "personal" => Ok(Self::Personal),
            "team" => Ok(Self::Team),
            "extension" => Ok(Self::Extension),
            other => Err(SkillRegistryError::Internal(anyhow::anyhow!(
                "unknown skill scope_kind `{other}`"
            ))),
        }
    }
}

/// Entity target kind that a versioned skill revision can be bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SkillBindingTargetKind {
    /// Custom agent configuration.
    Agent,
    /// Scheduled or event-driven routine.
    Routine,
    /// Autonomous teammate runtime.
    Teammate,
}

impl SkillBindingTargetKind {
    /// Canonical lowercase database token.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Routine => "routine",
            Self::Teammate => "teammate",
        }
    }

    /// Parse a database target kind token.
    pub fn parse_db(raw: &str) -> Result<Self, SkillRegistryError> {
        match raw {
            "agent" => Ok(Self::Agent),
            "routine" => Ok(Self::Routine),
            "teammate" => Ok(Self::Teammate),
            other => Err(SkillRegistryError::Internal(anyhow::anyhow!(
                "unknown skill binding target_kind `{other}`"
            ))),
        }
    }
}

/// Durable journal action recorded when a session loads or unloads a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, utoipa::ToSchema)]
#[cfg_attr(feature = "ai_tools", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SkillSessionAction {
    /// Skill revision was loaded into the session context.
    Loaded,
    /// Skill was unloaded from the session context.
    Unloaded,
}

impl SkillSessionAction {
    /// Canonical lowercase database token.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::Unloaded => "unloaded",
        }
    }

    /// Parse a database journal action token.
    pub fn parse_db(raw: &str) -> Result<Self, SkillRegistryError> {
        match raw {
            "loaded" => Ok(Self::Loaded),
            "unloaded" => Ok(Self::Unloaded),
            other => Err(SkillRegistryError::Internal(anyhow::anyhow!(
                "unknown skill session action `{other}`"
            ))),
        }
    }
}

/// Immutable append-only revision of a skill's markdown instructions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkillRevisionRecord {
    /// Revision UUID.
    pub id: Uuid,
    /// Owning skill UUID.
    pub skill_id: Uuid,
    /// Monotonically increasing 1-based revision number.
    pub revision_number: i32,
    /// Lowercase hex SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
    /// Full markdown body for this revision.
    pub markdown_body: String,
    /// Structured frontmatter metadata captured with this revision.
    pub frontmatter_json: serde_json::Value,
    /// Actor user ID or `"system"` that published this revision.
    pub created_by: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Version-pinned, SHA-256-verified binding between a skill revision and a target entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkillBindingRecord {
    /// Binding UUID.
    pub id: Uuid,
    /// Bound target entity kind (`agent`, `routine`, or `teammate`).
    pub target_kind: SkillBindingTargetKind,
    /// Bound target entity identifier.
    pub target_id: String,
    /// Bound skill UUID.
    pub skill_id: Uuid,
    /// Bound skill slug for display and routing.
    pub skill_slug: String,
    /// Bound skill title.
    pub skill_title: String,
    /// Pinned immutable revision UUID.
    pub pinned_revision_id: Uuid,
    /// Pinned 1-based revision number.
    pub pinned_revision_number: i32,
    /// Verified 64-character hex SHA-256 digest of the pinned revision.
    pub pinned_sha256: String,
    /// User ID that created the binding.
    pub created_by: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Summary card row for a registered skill in `/skills/v1/skills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredSkillSummary {
    /// Skill UUID.
    pub id: Uuid,
    /// URL-safe slug unique within its active scope.
    pub slug: String,
    /// Ownership scope (`system`, `personal`, `team`, or `extension`).
    pub scope_kind: SkillScopeKind,
    /// Owner user ID for `personal` skills.
    pub owner_user_id: Option<String>,
    /// Owner team UUID for `team` skills.
    pub owner_team_id: Option<Uuid>,
    /// Extension package ID for `extension` skills.
    pub extension_package_id: Option<String>,
    /// Source skill UUID when forked from a starter or shared skill.
    pub forked_from_skill_id: Option<Uuid>,
    /// Human-readable title.
    pub title: String,
    /// Short summary description used in catalog cards and routing.
    pub description: String,
    /// Normalized lowercase tags.
    pub tags: Vec<String>,
    /// Latest immutable revision UUID.
    pub latest_revision_id: Uuid,
    /// Latest 1-based revision number.
    pub latest_revision_number: i32,
    /// SHA-256 digest of the latest revision's markdown body.
    pub latest_content_sha256: String,
    /// Effective runtime enabled state for the caller.
    pub enabled: bool,
    /// Optional revision UUID pinned by the caller's installation preference.
    pub pinned_revision_id: Option<Uuid>,
    /// Count of active target bindings referencing this skill.
    pub active_bindings_count: i64,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last metadata or revision update timestamp (UTC).
    pub updated_at: DateTime<Utc>,
    /// Archive timestamp when soft-deleted.
    pub archived_at: Option<DateTime<Utc>>,
}

/// Full skill detail including latest markdown instructions, revision history, and target bindings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredSkillDetail {
    /// Skill UUID.
    pub id: Uuid,
    /// URL-safe slug unique within its active scope.
    pub slug: String,
    /// Ownership scope (`system`, `personal`, `team`, or `extension`).
    pub scope_kind: SkillScopeKind,
    /// Owner user ID for `personal` skills.
    pub owner_user_id: Option<String>,
    /// Owner team UUID for `team` skills.
    pub owner_team_id: Option<Uuid>,
    /// Extension package ID for `extension` skills.
    pub extension_package_id: Option<String>,
    /// Source skill UUID when forked from a starter or shared skill.
    pub forked_from_skill_id: Option<Uuid>,
    /// Human-readable title.
    pub title: String,
    /// Short summary description.
    pub description: String,
    /// Normalized lowercase tags.
    pub tags: Vec<String>,
    /// Latest immutable revision UUID.
    pub latest_revision_id: Uuid,
    /// Latest 1-based revision number.
    pub latest_revision_number: i32,
    /// SHA-256 digest of the latest revision's markdown body.
    pub latest_content_sha256: String,
    /// Latest revision's full markdown instructions.
    pub latest_markdown_body: String,
    /// Latest revision's frontmatter JSON metadata.
    pub latest_frontmatter_json: serde_json::Value,
    /// Effective runtime enabled state for the caller.
    pub enabled: bool,
    /// Optional revision UUID pinned by the caller's installation preference.
    pub pinned_revision_id: Option<Uuid>,
    /// Count of active target bindings referencing this skill.
    pub active_bindings_count: i64,
    /// Immutable revision history ordered newest first.
    pub revisions: Vec<SkillRevisionRecord>,
    /// Active bindings referencing this skill.
    pub bindings: Vec<SkillBindingRecord>,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
    /// Last metadata or revision update timestamp (UTC).
    pub updated_at: DateTime<Utc>,
    /// Archive timestamp when soft-deleted.
    pub archived_at: Option<DateTime<Utc>>,
}

/// Filter parameters for `GET /skills/v1/skills`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::IntoParams, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListRegisteredSkillsQuery {
    /// Optional scope filter (`system`, `personal`, `team`, or `extension`).
    #[serde(default)]
    pub scope_kind: Option<SkillScopeKind>,
    /// When `true`, return only skills whose effective runtime `enabled` flag is `true`.
    #[serde(default)]
    pub enabled_only: Option<bool>,
    /// Case-insensitive substring filter over title, slug, description, and tags.
    #[serde(default)]
    pub query: Option<String>,
    /// Optional exact lowercase tag filter.
    #[serde(default)]
    pub tag: Option<String>,
    /// Optional team UUID filter.
    #[serde(default)]
    pub team_id: Option<Uuid>,
    /// Include archived personal/team skills when `true`.
    #[serde(default)]
    pub include_archived: Option<bool>,
}

/// Catalog response from `GET /skills/v1/skills`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListRegisteredSkillsResponse {
    /// Merged starter, personal, team, and extension skills visible to the caller.
    pub items: Vec<RegisteredSkillSummary>,
}

/// Request payload for `POST /skills/v1/skills` (create from scratch or fork an existing skill).
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRegisteredSkillCommand {
    /// Optional explicit slug; derived from `title` when omitted.
    #[serde(default)]
    pub slug: Option<String>,
    /// Target scope (`personal` default, or `team` when `owner_team_id` is set).
    #[serde(default)]
    pub scope_kind: Option<SkillScopeKind>,
    /// Owning team UUID when creating or forking a `team` skill.
    #[serde(default)]
    pub owner_team_id: Option<Uuid>,
    /// Optional source skill UUID to fork from (starter, personal, team, or extension).
    #[serde(default)]
    pub fork_from_skill_id: Option<Uuid>,
    /// Skill title (optional when forking; defaults to `<Source Title> (Fork)`).
    #[serde(default)]
    pub title: Option<String>,
    /// Short description (inherits source description when forking if omitted).
    #[serde(default)]
    pub description: Option<String>,
    /// Tags applied to the skill (inherits source tags when forking if omitted).
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Initial revision 1 markdown instructions (inherits source markdown when forking if omitted).
    #[serde(default)]
    pub markdown_body: Option<String>,
    /// Optional structured frontmatter JSON object.
    #[serde(default)]
    pub frontmatter_json: Option<serde_json::Value>,
}

/// Request payload for `PATCH /skills/v1/skills/{skill_id}`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRegisteredSkillCommand {
    /// Optional new slug.
    #[serde(default)]
    pub slug: Option<String>,
    /// Optional new title.
    #[serde(default)]
    pub title: Option<String>,
    /// Optional new description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional replacement tag list.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// When set, appends a new immutable `skill_revisions` entry with verified SHA-256 digest.
    #[serde(default)]
    pub markdown_body: Option<String>,
    /// Optional frontmatter JSON stored with a newly published revision.
    #[serde(default)]
    pub frontmatter_json: Option<serde_json::Value>,
}

/// Request payload for `POST /skills/v1/skills/{skill_id}/toggle`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ToggleRegisteredSkillCommand {
    /// Desired runtime enabled state (`true` = active immediately, `false` = disabled immediately).
    pub enabled: bool,
    /// Optional team UUID to toggle at team installation level instead of personal level.
    #[serde(default)]
    pub team_id: Option<Uuid>,
    /// Optional pinned revision UUID for this installation.
    #[serde(default)]
    pub pinned_revision_id: Option<Uuid>,
}

/// Response from `POST /skills/v1/skills/{skill_id}/toggle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ToggleRegisteredSkillResponse {
    /// Toggled skill UUID.
    pub skill_id: Uuid,
    /// Effective enabled state after the toggle.
    pub enabled: bool,
    /// Optional pinned revision UUID on the installation record.
    pub pinned_revision_id: Option<Uuid>,
    /// Timestamp of the toggle mutation (UTC).
    pub updated_at: DateTime<Utc>,
}

/// Response from `DELETE /skills/v1/skills/{skill_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRegisteredSkillResponse {
    /// Archived skill UUID.
    pub skill_id: Uuid,
    /// Archive timestamp (UTC).
    pub archived_at: DateTime<Utc>,
}

/// Filter parameters for `GET /skills/v1/bindings`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::IntoParams, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListSkillBindingsQuery {
    /// Optional target entity kind filter.
    #[serde(default)]
    pub target_kind: Option<SkillBindingTargetKind>,
    /// Optional target entity ID filter.
    #[serde(default)]
    pub target_id: Option<String>,
    /// Optional skill UUID filter.
    #[serde(default)]
    pub skill_id: Option<Uuid>,
}

/// Response from `GET /skills/v1/bindings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListSkillBindingsResponse {
    /// Matching version-pinned bindings visible to the caller.
    pub items: Vec<SkillBindingRecord>,
}

/// Request payload for `POST /skills/v1/bindings`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateSkillBindingCommand {
    /// Target entity kind (`agent`, `routine`, or `teammate`).
    pub target_kind: SkillBindingTargetKind,
    /// Target entity identifier.
    pub target_id: String,
    /// Skill UUID to bind.
    pub skill_id: Uuid,
    /// Optional specific revision UUID to pin (defaults to the skill's latest revision).
    #[serde(default)]
    pub pinned_revision_id: Option<Uuid>,
    /// Optional expected 64-character hex SHA-256 digest verified before persisting the binding.
    #[serde(default)]
    pub expected_sha256: Option<String>,
}

/// Response from `DELETE /skills/v1/bindings/{binding_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSkillBindingResponse {
    /// Deleted binding UUID.
    pub binding_id: Uuid,
    /// Always `true` once removed.
    pub deleted: bool,
}

/// Single durable event row in `skill_session_journal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkillSessionJournalEntry {
    /// Journal entry UUID.
    pub id: Uuid,
    /// Runtime session identifier.
    pub session_id: String,
    /// Skill UUID loaded or unloaded.
    pub skill_id: Uuid,
    /// Skill revision UUID associated with the event.
    pub revision_id: Uuid,
    /// Durable action (`loaded` or `unloaded`).
    pub action: SkillSessionAction,
    /// The user message (counted from 0) a routed load rode with; absent for explicit loads.
    pub request_index: Option<i32>,
    /// Event timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Folded skill entry currently loaded in a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionSkill {
    /// Skill UUID.
    pub skill_id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Skill title.
    pub title: String,
    /// Skill short description.
    pub description: String,
    /// Skill ownership scope.
    pub scope_kind: SkillScopeKind,
    /// Loaded immutable revision UUID.
    pub revision_id: Uuid,
    /// Loaded 1-based revision number.
    pub revision_number: i32,
    /// Verified SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
    /// Full markdown instructions for the loaded revision.
    pub markdown_body: String,
    /// Live runtime toggle state (`false` removes the skill from `effective_skills` immediately).
    pub runtime_enabled: bool,
    /// Timestamp of the most recent `loaded` journal entry for this skill.
    pub loaded_at: DateTime<Utc>,
    /// The user message (counted from 0) the skill rides with; absent when loaded explicitly.
    pub request_index: Option<i32>,
}

/// A user's own Drive skill document not yet imported into the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacySkillDocument {
    /// The document id, kept as the imported skill's id so old references resolve.
    pub document_id: Uuid,
    /// The document name.
    pub title: String,
    /// The document's skill description, empty when it has none.
    pub description: String,
}

/// A skill the runtime may route a request to: enabled for the caller and not archived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutableSkill {
    /// Skill UUID.
    pub id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// When to use the skill.
    pub description: String,
    /// Last metadata or revision change.
    pub updated_at: DateTime<Utc>,
}

/// The instructions the runtime reads for a skill: the caller's pinned revision, else the latest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSkillContent {
    /// Skill UUID.
    pub skill_id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Revision UUID read.
    pub revision_id: Uuid,
    /// SHA-256 verified markdown of that revision.
    pub markdown_body: String,
}

/// A skill bound to an agent, routine, or teammate at a digest-pinned revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundSkill {
    /// Skill UUID.
    pub skill_id: Uuid,
    /// Skill slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Pinned revision UUID.
    pub revision_id: Uuid,
    /// SHA-256 digest the binding pinned, verified against `markdown_body`.
    pub pinned_sha256: String,
    /// The pinned revision's markdown.
    pub markdown_body: String,
}

/// Render bound skills as one instructions block for a runtime's system prompt.
pub fn render_bound_skills(skills: &[BoundSkill]) -> Option<String> {
    if skills.is_empty() {
        return None;
    }
    let mut out = String::from(
        "<bound_skills>\nFollow these skills, bound to you by your owner, whenever a request calls for them.\n",
    );
    for skill in skills {
        out.push_str(&format!(
            "<skill slug=\"{}\" title=\"{}\" sha256=\"{}\">\n{}\n</skill>\n",
            skill.slug,
            skill.title.replace('"', "'"),
            skill.pinned_sha256,
            skill.markdown_body.trim_end()
        ));
    }
    out.push_str("</bound_skills>");
    Some(out)
}

/// Resolved durable skill state for a runtime session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkillSessionState {
    /// Runtime session identifier.
    pub session_id: String,
    /// Skills currently in `loaded` state after folding the durable journal.
    pub loaded_skills: Vec<ActiveSessionSkill>,
    /// Subset of `loaded_skills` whose live runtime toggle is currently enabled and SHA-256 verified.
    pub effective_skills: Vec<ActiveSessionSkill>,
    /// Chronological durable load/unload journal for this session.
    pub journal: Vec<SkillSessionJournalEntry>,
}

/// Request payload for `POST /skills/v1/sessions/{session_id}/load`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionLoadSkillCommand {
    /// Skill UUID to load (provide `skill_id` or `slug`).
    #[serde(default)]
    pub skill_id: Option<Uuid>,
    /// Skill slug to load when `skill_id` is omitted.
    #[serde(default)]
    pub slug: Option<String>,
    /// Optional explicit revision UUID to load (defaults to pinned installation revision or latest).
    #[serde(default)]
    pub revision_id: Option<Uuid>,
}

/// Request payload for `POST /skills/v1/sessions/{session_id}/unload`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionUnloadSkillCommand {
    /// Skill UUID to unload (provide `skill_id` or `slug`).
    #[serde(default)]
    pub skill_id: Option<Uuid>,
    /// Skill slug to unload when `skill_id` is omitted.
    #[serde(default)]
    pub slug: Option<String>,
}

/// Domain errors returned by the standalone Skills service.
#[derive(Debug, thiserror::Error)]
pub enum SkillRegistryError {
    /// Requested skill, revision, or binding does not exist or is invisible to the caller.
    #[error("skill resource not found")]
    NotFound,
    /// Caller lacks permission to mutate or bind the skill.
    #[error("{0}")]
    Forbidden(String),
    /// Validation failure on input parameters.
    #[error("{0}")]
    BadRequest(String),
    /// Uniqueness or SHA-256 digest mismatch conflict.
    #[error("{0}")]
    Conflict(String),
    /// Unexpected persistence or internal failure.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// Compute the lowercase 64-character hex SHA-256 digest of a skill markdown body.
pub fn compute_markdown_sha256(markdown_body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(markdown_body.as_bytes());
    hex::encode(hasher.finalize())
}

/// Verify that `markdown_body` hashes to `expected_sha256` (case-insensitive 64-char hex).
pub fn verify_markdown_sha256(
    markdown_body: &str,
    expected_sha256: &str,
) -> Result<String, SkillRegistryError> {
    let normalized_expected = expected_sha256.trim().to_ascii_lowercase();
    if normalized_expected.len() != 64
        || !normalized_expected
            .chars()
            .all(|ch| ch.is_ascii_hexdigit())
    {
        return Err(SkillRegistryError::BadRequest(
            "expectedSha256 must be a 64-character hexadecimal SHA-256 digest".to_string(),
        ));
    }
    let actual = compute_markdown_sha256(markdown_body);
    if actual != normalized_expected {
        return Err(SkillRegistryError::Conflict(format!(
            "skill revision SHA-256 mismatch: expected {normalized_expected}, computed {actual}"
        )));
    }
    Ok(actual)
}

/// Normalize a human title or raw slug into a clean URL-safe kebab-case slug.
pub fn normalize_skill_slug(raw: &str) -> Result<String, SkillRegistryError> {
    let mut slug = String::with_capacity(raw.len().min(MAX_SKILL_SLUG_CHARS));
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch.is_whitespace()) && !slug.is_empty() && !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        return Err(SkillRegistryError::BadRequest(
            "skill slug must contain at least one ASCII letter or digit".to_string(),
        ));
    }
    if slug.len() > MAX_SKILL_SLUG_CHARS {
        slug.truncate(MAX_SKILL_SLUG_CHARS);
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    Ok(slug)
}

/// Extract simple `key: value` YAML frontmatter pairs when `markdown_body` begins with `---`.
pub fn extract_frontmatter_json(markdown_body: &str) -> serde_json::Value {
    let mut lines = markdown_body.lines();
    if lines.next().map(str::trim) != Some("---") {
        return serde_json::json!({});
    }
    let mut map = serde_json::Map::new();
    let mut closed = false;
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            closed = true;
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() {
                map.insert(
                    key.to_string(),
                    serde_json::Value::String(val.to_string()),
                );
            }
        }
    }
    if closed {
        serde_json::Value::Object(map)
    } else {
        serde_json::json!({})
    }
}
