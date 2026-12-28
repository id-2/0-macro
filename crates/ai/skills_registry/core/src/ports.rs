//! Domain ports defining repository and service boundaries for the standalone Skills service.

use std::future::Future;

use bot_id::BotId;
use uuid::Uuid;

use super::{
    models::{
        ArchiveRegisteredSkillResponse, BoundSkill, CreateRegisteredSkillCommand,
        CreateSkillBindingCommand, DeleteSkillBindingResponse, LegacySkillDocument,
        ListRegisteredSkillsQuery, ListRegisteredSkillsResponse, ListSkillBindingsQuery,
        ListSkillBindingsResponse, RegisteredSkillDetail, RoutableSkill, RuntimeSkillContent,
        SessionLoadSkillCommand, SessionUnloadSkillCommand, SkillBindingRecord,
        SkillBindingTargetKind, SkillRegistryError, SkillRevisionRecord, SkillScopeKind,
        SkillSessionAction, SkillSessionJournalEntry, SkillSessionState,
        ToggleRegisteredSkillCommand, ToggleRegisteredSkillResponse, UpdateRegisteredSkillCommand,
    },
    starter_catalog::StarterSkillSeed,
};

/// Normalized input persisted when creating a new skill and its initial revision 1.
#[derive(Debug, Clone)]
pub struct NewSkillRecord {
    /// Skill UUID.
    pub skill_id: Uuid,
    /// Normalized slug.
    pub slug: String,
    /// Validated scope (`personal` or `team`).
    pub scope_kind: SkillScopeKind,
    /// Owner user ID when `scope_kind == Personal`.
    pub owner_user_id: Option<String>,
    /// Owner team UUID when `scope_kind == Team`.
    pub owner_team_id: Option<Uuid>,
    /// Optional source skill UUID when forked.
    pub forked_from_skill_id: Option<Uuid>,
    /// Validated title.
    pub title: String,
    /// Validated description.
    pub description: String,
    /// Normalized lowercase tags.
    pub tags: Vec<String>,
    /// Initial revision 1 UUID.
    pub revision_id: Uuid,
    /// Verified 64-character hex SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
    /// Markdown instructions for revision 1.
    pub markdown_body: String,
    /// Structured frontmatter JSON.
    pub frontmatter_json: serde_json::Value,
    /// Creator user ID.
    pub created_by: String,
}

/// Normalized mutation persisted when updating metadata and optionally appending a new revision.
#[derive(Debug, Clone)]
pub struct SkillUpdatePlan {
    /// Optional new slug.
    pub slug: Option<String>,
    /// Optional new title.
    pub title: Option<String>,
    /// Optional new description.
    pub description: Option<String>,
    /// Optional replacement tags.
    pub tags: Option<Vec<String>>,
    /// Optional new immutable revision to append.
    pub new_revision: Option<NewRevisionPayload>,
}

/// Markdown of an appended revision.
#[derive(Debug, Clone)]
pub enum NewRevisionBody {
    /// New text from the caller.
    Replaced {
        /// Full markdown body.
        markdown_body: String,
        /// Verified 64-character hex SHA-256 digest.
        content_sha256: String,
    },
    /// The body the skill has when the revision is appended. The repository
    /// reads it under its lock, so an edit saved meanwhile is kept.
    Latest,
}

/// Immutable revision payload appended during a skill content update.
#[derive(Debug, Clone)]
pub struct NewRevisionPayload {
    /// Fresh revision UUID.
    pub revision_id: Uuid,
    /// Markdown the revision holds.
    pub body: NewRevisionBody,
    /// Frontmatter JSON object.
    pub frontmatter_json: serde_json::Value,
    /// Actor user ID.
    pub created_by: String,
}

/// Raw durable journal row joined with its skill and revision metadata for session state folding.
#[derive(Debug, Clone)]
pub struct StoredSessionJournalRow {
    /// Journal entry metadata.
    pub entry: SkillSessionJournalEntry,
    /// Skill slug.
    pub slug: String,
    /// Skill title.
    pub title: String,
    /// Skill description.
    pub description: String,
    /// Skill scope.
    pub scope_kind: SkillScopeKind,
    /// Loaded revision number.
    pub revision_number: i32,
    /// Stored SHA-256 digest on the revision row.
    pub content_sha256: String,
    /// Stored markdown body on the revision row.
    pub markdown_body: String,
    /// Current live runtime enabled state for the caller.
    pub runtime_enabled: bool,
    /// Whether the skill is archived, or belongs to a team the caller has left. Such a skill
    /// is not part of the session any more, so its text is not returned either.
    pub is_unavailable: bool,
}

/// A skill's runtime revision with the digest stored beside it, verified by the service.
#[derive(Debug, Clone)]
pub struct StoredRuntimeSkill {
    /// The revision content.
    pub content: RuntimeSkillContent,
    /// Stored SHA-256 digest on the revision row.
    pub content_sha256: String,
}

/// A binding's pinned revision with the digest stored on the revision row.
#[derive(Debug, Clone)]
pub struct StoredBoundSkill {
    /// The binding's pinned skill.
    pub skill: BoundSkill,
    /// Stored SHA-256 digest on the revision row.
    pub content_sha256: String,
}

/// Persistence boundary implemented by PostgreSQL (`skills_registry_outbound`) and in-memory test fakes.
pub trait SkillsRegistryRepository: Send + Sync + 'static {
    /// Idempotently seed built-in first-party starter skills (`ON CONFLICT DO NOTHING`).
    fn ensure_starter_skills(
        &self,
        seeds: &[StarterSkillSeed],
    ) -> impl Future<Output = Result<(), SkillRegistryError>> + Send;

    /// Check whether `user_id` is a member of `team_id`.
    fn is_team_member(
        &self,
        user_id: &str,
        team_id: Uuid,
    ) -> impl Future<Output = Result<bool, SkillRegistryError>> + Send;

    /// List accessible skills merged across `system`, `personal`, `team`, and `extension` scopes.
    fn list_skills(
        &self,
        user_id: &str,
        query: &ListRegisteredSkillsQuery,
    ) -> impl Future<Output = Result<ListRegisteredSkillsResponse, SkillRegistryError>> + Send;

    /// Fetch full detail (latest revision, all revisions, and bindings) for an accessible skill.
    fn get_skill_detail(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<Option<RegisteredSkillDetail>, SkillRegistryError>> + Send;

    /// Find an accessible skill UUID by slug (preferring personal -> team -> extension -> system).
    fn resolve_accessible_skill_by_slug(
        &self,
        user_id: &str,
        slug: &str,
    ) -> impl Future<Output = Result<Option<Uuid>, SkillRegistryError>> + Send;

    /// Persist a new skill and its initial revision 1 atomically.
    fn insert_skill(
        &self,
        record: &NewSkillRecord,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Update skill metadata and optionally append a new immutable revision (`revision_number + 1`).
    fn update_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        plan: &SkillUpdatePlan,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Soft-archive a skill (`archived_at = now()`).
    fn archive_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<ArchiveRegisteredSkillResponse, SkillRegistryError>> + Send;

    /// Upsert a per-user or per-team installation runtime `enabled` toggle and optional pinned revision.
    fn upsert_installation_toggle(
        &self,
        user_id: &str,
        skill_id: Uuid,
        team_id: Option<Uuid>,
        enabled: bool,
        pinned_revision_id: Option<Uuid>,
    ) -> impl Future<Output = Result<ToggleRegisteredSkillResponse, SkillRegistryError>> + Send;

    /// Fetch a specific revision belonging to `skill_id`.
    fn get_skill_revision(
        &self,
        skill_id: Uuid,
        revision_id: Uuid,
    ) -> impl Future<Output = Result<Option<SkillRevisionRecord>, SkillRegistryError>> + Send;

    /// List bindings visible to `user_id` matching optional target/skill filters.
    fn list_bindings(
        &self,
        user_id: &str,
        query: &ListSkillBindingsQuery,
    ) -> impl Future<Output = Result<Vec<SkillBindingRecord>, SkillRegistryError>> + Send;

    /// Upsert a version-pinned, SHA-256-verified binding on `(target_kind, target_id, skill_id)`.
    fn upsert_binding(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
        skill_id: Uuid,
        pinned_revision_id: Uuid,
        pinned_sha256: &str,
    ) -> impl Future<Output = Result<SkillBindingRecord, SkillRegistryError>> + Send;

    /// Delete a binding visible to `user_id`.
    fn delete_binding(
        &self,
        user_id: &str,
        binding_id: Uuid,
    ) -> impl Future<Output = Result<bool, SkillRegistryError>> + Send;

    /// Append a `loaded` or `unloaded` row to `skill_session_journal`.
    fn append_session_journal(
        &self,
        user_id: &str,
        session_id: &str,
        skill_id: Uuid,
        revision_id: Uuid,
        action: SkillSessionAction,
        request_index: Option<i32>,
    ) -> impl Future<Output = Result<SkillSessionJournalEntry, SkillRegistryError>> + Send;
    /// Up to `limit` non-archived skills enabled for `user_id`, most recently updated first.
    fn list_routable_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<RoutableSkill>, SkillRegistryError>> + Send;
    /// The caller's pinned revision (else the latest) of a non-archived accessible skill.
    fn get_runtime_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<Option<StoredRuntimeSkill>, SkillRegistryError>> + Send;
    /// The non-archived skills bound to a target and enabled for `user_id`, oldest binding
    /// first. A team's skill is left out for a person who is not in the team. A colleague's
    /// personal skill stays: they attached it for everyone who uses the target.
    fn list_bound_skills(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredBoundSkill>, SkillRegistryError>> + Send;
    /// Whether `user_id` owns, or belongs to the team owning, the agent, routine, or teammate.
    fn can_manage_binding_target(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> impl Future<Output = Result<bool, SkillRegistryError>> + Send;

    /// Up to `limit` of `user_id`'s own Drive skill documents not yet imported, newest first.
    fn list_unimported_legacy_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<LegacySkillDocument>, SkillRegistryError>> + Send;

    /// Read all chronological journal rows for `(user_id, session_id)` with live skill/toggle state.
    fn list_session_journal_rows(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredSessionJournalRow>, SkillRegistryError>> + Send;
}

/// Application service boundary exposed to HTTP (`/skills/v1`) and MCP (`skills_*`) inbound adapters.
pub trait SkillsRegistryService: Send + Sync + 'static {
    /// The same registry as `bot` may use it: a skill its owner turned off for
    /// it is not listed, loaded, routed to or bound, and reading it is refused.
    /// `bot` must come from the server's own session or a verified credential.
    #[must_use]
    fn for_bot(&self, bot: BotId) -> Self
    where
        Self: Sized;

    /// List merged starter, personal, team, and extension skills visible to `user_id`.
    fn list_skills(
        &self,
        user_id: &str,
        query: ListRegisteredSkillsQuery,
    ) -> impl Future<Output = Result<ListRegisteredSkillsResponse, SkillRegistryError>> + Send;

    /// Create a personal/team skill or fork an accessible starter/shared skill.
    fn create_skill(
        &self,
        user_id: &str,
        cmd: CreateRegisteredSkillCommand,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Get full detail, latest markdown, immutable revision history, and bindings for a skill.
    fn get_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Read a skill by UUID or slug (used by MCP `skills.read` and SDK lookup).
    fn get_skill_by_id_or_slug(
        &self,
        user_id: &str,
        id_or_slug: &str,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Update skill metadata or publish a new immutable `skill_revisions` entry.
    fn update_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        cmd: UpdateRegisteredSkillCommand,
    ) -> impl Future<Output = Result<RegisteredSkillDetail, SkillRegistryError>> + Send;

    /// Soft-archive a personal or team skill.
    fn archive_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<ArchiveRegisteredSkillResponse, SkillRegistryError>> + Send;

    /// Toggle runtime `enabled` state immediately without restarting sessions.
    fn toggle_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        cmd: ToggleRegisteredSkillCommand,
    ) -> impl Future<Output = Result<ToggleRegisteredSkillResponse, SkillRegistryError>> + Send;

    /// List versioned bindings filtered by target or skill.
    fn list_bindings(
        &self,
        user_id: &str,
        query: ListSkillBindingsQuery,
    ) -> impl Future<Output = Result<ListSkillBindingsResponse, SkillRegistryError>> + Send;

    /// Create or update a digest-pinned skill binding on an agent, routine, or teammate.
    fn create_binding(
        &self,
        user_id: &str,
        cmd: CreateSkillBindingCommand,
    ) -> impl Future<Output = Result<SkillBindingRecord, SkillRegistryError>> + Send;

    /// Remove a skill binding.
    fn delete_binding(
        &self,
        user_id: &str,
        binding_id: Uuid,
    ) -> impl Future<Output = Result<DeleteSkillBindingResponse, SkillRegistryError>> + Send;

    /// Resolve durable session loaded and effective skills from `skill_session_journal`.
    fn get_session_skills(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> impl Future<Output = Result<SkillSessionState, SkillRegistryError>> + Send;

    /// Durably load a skill revision into a session and return updated effective session state.
    fn load_session_skill(
        &self,
        user_id: &str,
        session_id: &str,
        cmd: SessionLoadSkillCommand,
    ) -> impl Future<Output = Result<SkillSessionState, SkillRegistryError>> + Send;

    /// Durably unload a skill from a session and return updated effective session state.
    fn unload_session_skill(
        &self,
        user_id: &str,
        session_id: &str,
        cmd: SessionUnloadSkillCommand,
    ) -> impl Future<Output = Result<SkillSessionState, SkillRegistryError>> + Send;
    /// Skills a runtime may route `user_id`'s requests to, most recently updated first.
    fn list_routable_skills(
        &self,
        user_id: &str,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<RoutableSkill>, SkillRegistryError>> + Send;
    /// Read a skill's runtime instructions (pinned revision, else latest), digest verified.
    fn read_runtime_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> impl Future<Output = Result<RuntimeSkillContent, SkillRegistryError>> + Send;
    /// Journal skills a runtime routed to request `request_index` of a session and
    /// return the session's state.
    fn record_routed_session_skills(
        &self,
        user_id: &str,
        session_id: &str,
        request_index: u32,
        skill_ids: &[Uuid],
    ) -> impl Future<Output = Result<SkillSessionState, SkillRegistryError>> + Send;
    /// The digest-verified skills bound to an agent, routine, or teammate, as `user_id` runs it.
    fn resolve_bound_skills(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> impl Future<Output = Result<Vec<BoundSkill>, SkillRegistryError>> + Send;
    /// `user_id`'s own Drive skill documents not yet imported, newest first.
    fn list_unimported_legacy_skills(
        &self,
        user_id: &str,
    ) -> impl Future<Output = Result<Vec<LegacySkillDocument>, SkillRegistryError>> + Send;
    /// Import a Drive skill document as a personal skill whose id is the document id.
    /// Importing an already imported document changes nothing.
    fn import_legacy_skill(
        &self,
        user_id: &str,
        document: LegacySkillDocument,
        markdown_body: String,
    ) -> impl Future<Output = Result<(), SkillRegistryError>> + Send;
}
