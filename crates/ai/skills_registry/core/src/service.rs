//! Domain service implementation for the standalone Skills service.

#[cfg(test)]
mod test;

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use bot_id::BotId;
use skills_core::ports::BotSkillSetRepo;
use tokio::sync::OnceCell;
use uuid::Uuid;

use super::{
    models::{
        ActiveSessionSkill, ArchiveRegisteredSkillResponse, BoundSkill,
        CreateRegisteredSkillCommand, CreateSkillBindingCommand, DeleteSkillBindingResponse,
        LegacySkillDocument, ListRegisteredSkillsQuery, ListRegisteredSkillsResponse,
        ListSkillBindingsQuery, ListSkillBindingsResponse, MAX_SKILL_DESCRIPTION_CHARS,
        MAX_SKILL_MARKDOWN_BYTES, MAX_SKILL_TAGS, MAX_SKILL_TITLE_CHARS, RegisteredSkillDetail,
        RoutableSkill, RuntimeSkillContent, SessionLoadSkillCommand, SessionUnloadSkillCommand,
        SkillBindingRecord, SkillBindingTargetKind, SkillRegistryError, SkillScopeKind,
        SkillSessionAction, SkillSessionState, ToggleRegisteredSkillCommand,
        ToggleRegisteredSkillResponse, UpdateRegisteredSkillCommand, compute_markdown_sha256,
        extract_frontmatter_json, normalize_skill_slug, verify_markdown_sha256,
    },
    ports::{
        NewRevisionPayload, NewSkillRecord, SkillUpdatePlan, SkillsRegistryRepository,
        SkillsRegistryService, StoredSessionJournalRow,
    },
    starter_catalog::{StarterSkillSeed, builtin_starter_skills},
};

/// Drive skill documents imported per listing.
const LEGACY_IMPORT_BATCH: i64 = 50;

/// Domain service orchestrating skill lifecycle, SHA-256 revision integrity, bindings, and session journal state.
#[derive(Clone)]
pub struct SkillsRegistryServiceImpl<R> {
    repo: R,
    starter_seeds: Arc<Vec<StarterSkillSeed>>,
    /// Set once this process has seeded the built-in catalog.
    seeded: Arc<OnceCell<()>>,
    /// The skills each bot's owner turned off for it.
    skill_sets: Arc<dyn BotSkillSetRepo>,
    /// The bot whose skill set limits this service.
    acting: Option<BotId>,
}

impl<R> SkillsRegistryServiceImpl<R> {
    /// Construct a new domain service backed by `repo`, the built-in first-party starter catalog,
    /// and the skill sets that limit it once it serves a bot.
    pub fn new(repo: R, skill_sets: Arc<dyn BotSkillSetRepo>) -> Self {
        Self {
            repo,
            starter_seeds: Arc::new(builtin_starter_skills()),
            seeded: Arc::new(OnceCell::new()),
            skill_sets,
            acting: None,
        }
    }
}

fn validate_non_empty_trimmed(
    raw: &str,
    field: &str,
    max_chars: usize,
) -> Result<String, SkillRegistryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SkillRegistryError::BadRequest(format!(
            "{field} must not be empty"
        )));
    }
    if trimmed.chars().count() > max_chars {
        return Err(SkillRegistryError::BadRequest(format!(
            "{field} exceeds maximum length of {max_chars} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_description(raw: &str) -> Result<String, SkillRegistryError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_SKILL_DESCRIPTION_CHARS {
        return Err(SkillRegistryError::BadRequest(format!(
            "description exceeds maximum length of {MAX_SKILL_DESCRIPTION_CHARS} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_markdown_body(raw: &str) -> Result<String, SkillRegistryError> {
    if raw.trim().is_empty() {
        return Err(SkillRegistryError::BadRequest(
            "markdownBody must not be empty".to_string(),
        ));
    }
    if raw.len() > MAX_SKILL_MARKDOWN_BYTES {
        return Err(SkillRegistryError::BadRequest(format!(
            "markdownBody exceeds maximum size of {MAX_SKILL_MARKDOWN_BYTES} bytes"
        )));
    }
    Ok(raw.to_string())
}

fn normalize_tags(raw_tags: Vec<String>) -> Result<Vec<String>, SkillRegistryError> {
    if raw_tags.len() > MAX_SKILL_TAGS {
        return Err(SkillRegistryError::BadRequest(format!(
            "too many tags (maximum {MAX_SKILL_TAGS})"
        )));
    }
    let mut normalized = Vec::with_capacity(raw_tags.len());
    for raw in raw_tags {
        let tag = raw.trim().to_ascii_lowercase();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > 48 {
            return Err(SkillRegistryError::BadRequest(
                "each tag must be at most 48 characters".to_string(),
            ));
        }
        if !normalized.contains(&tag) {
            normalized.push(tag);
        }
    }
    Ok(normalized)
}

fn validate_frontmatter_object(
    value: Option<serde_json::Value>,
    markdown_body: &str,
) -> Result<serde_json::Value, SkillRegistryError> {
    match value {
        Some(v) => {
            if !v.is_object() {
                return Err(SkillRegistryError::BadRequest(
                    "frontmatterJson must be a JSON object".to_string(),
                ));
            }
            Ok(v)
        }
        None => Ok(extract_frontmatter_json(markdown_body)),
    }
}

/// Fold chronological durable journal rows into `loaded_skills` and runtime-filtered `effective_skills`.
pub fn fold_session_journal(
    session_id: &str,
    rows: Vec<StoredSessionJournalRow>,
) -> Result<SkillSessionState, SkillRegistryError> {
    let mut journal = Vec::with_capacity(rows.len());
    let mut loaded_by_skill: BTreeMap<Uuid, (usize, ActiveSessionSkill)> = BTreeMap::new();

    for (order_idx, row) in rows.into_iter().enumerate() {
        let action = row.entry.action;
        let skill_id = row.entry.skill_id;
        let revision_id = row.entry.revision_id;
        let created_at = row.entry.created_at;
        let request_index = row.entry.request_index;
        journal.push(row.entry);

        match action {
            SkillSessionAction::Loaded => {
                if row.is_unavailable {
                    loaded_by_skill.remove(&skill_id);
                    continue;
                }
                verify_markdown_sha256(&row.markdown_body, &row.content_sha256)?;
                loaded_by_skill.insert(
                    skill_id,
                    (
                        order_idx,
                        ActiveSessionSkill {
                            skill_id,
                            slug: row.slug,
                            title: row.title,
                            description: row.description,
                            scope_kind: row.scope_kind,
                            revision_id,
                            revision_number: row.revision_number,
                            content_sha256: row.content_sha256,
                            markdown_body: row.markdown_body,
                            runtime_enabled: row.runtime_enabled,
                            loaded_at: created_at,
                            request_index,
                        },
                    ),
                );
            }
            SkillSessionAction::Unloaded => {
                loaded_by_skill.remove(&skill_id);
            }
        }
    }

    let mut ordered: Vec<(usize, ActiveSessionSkill)> = loaded_by_skill.into_values().collect();
    ordered.sort_by_key(|(idx, _)| *idx);

    let loaded_skills: Vec<ActiveSessionSkill> =
        ordered.into_iter().map(|(_, skill)| skill).collect();
    let effective_skills: Vec<ActiveSessionSkill> = loaded_skills
        .iter()
        .filter(|skill| skill.runtime_enabled)
        .cloned()
        .collect();

    Ok(SkillSessionState {
        session_id: session_id.to_string(),
        loaded_skills,
        effective_skills,
        journal,
    })
}

impl<R: SkillsRegistryRepository> SkillsRegistryServiceImpl<R> {
    /// Seed the built-in catalog once per process, so every user, new or
    /// not, sees it; a failed seed is retried by the next call.
    async fn ensure_seeded(&self) -> Result<(), SkillRegistryError> {
        self.seeded
            .get_or_try_init(|| self.repo.ensure_starter_skills(&self.starter_seeds))
            .await
            .map(|_| ())
    }

    /// The skills turned off for the acting bot. A failed read is an error,
    /// never an empty set: the bot must not get back what its owner took away.
    async fn turned_off(&self) -> Result<HashSet<Uuid>, SkillRegistryError> {
        let Some(bot) = self.acting else {
            return Ok(HashSet::new());
        };
        self.skill_sets
            .turned_off(bot)
            .await
            .map_err(|error| SkillRegistryError::Internal(error.into()))
    }

    async fn refuse_turned_off(&self, skill_id: Uuid) -> Result<(), SkillRegistryError> {
        if self.turned_off().await?.contains(&skill_id) {
            return Err(SkillRegistryError::Forbidden(
                "this skill is turned off for this agent; its owner can turn it on".to_string(),
            ));
        }
        Ok(())
    }

    /// The detail of a skill the caller, and the acting bot, may use.
    async fn usable_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        self.refuse_turned_off(skill_id).await?;
        self.repo
            .get_skill_detail(user_id, skill_id)
            .await?
            .ok_or(SkillRegistryError::NotFound)
    }

    /// A session's state from its journal, without the skills turned off
    /// since they were loaded.
    async fn session_state(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<SkillSessionState, SkillRegistryError> {
        let turned_off = self.turned_off().await?;
        let mut rows = self
            .repo
            .list_session_journal_rows(user_id, session_id)
            .await?;
        rows.retain(|row| !turned_off.contains(&row.entry.skill_id));
        fold_session_journal(session_id, rows)
    }

    async fn resolve_skill_id_from_id_or_slug(
        &self,
        user_id: &str,
        skill_id: Option<Uuid>,
        slug: Option<&str>,
    ) -> Result<Uuid, SkillRegistryError> {
        match (skill_id, slug.map(str::trim).filter(|s| !s.is_empty())) {
            (Some(id), _) => Ok(id),
            (None, Some(raw_slug)) => {
                if let Ok(parsed_uuid) = Uuid::parse_str(raw_slug) {
                    return Ok(parsed_uuid);
                }
                let normalized = normalize_skill_slug(raw_slug)?;
                self.repo
                    .resolve_accessible_skill_by_slug(user_id, &normalized)
                    .await?
                    .ok_or(SkillRegistryError::NotFound)
            }
            (None, None) => Err(SkillRegistryError::BadRequest(
                "either skillId or slug must be provided".to_string(),
            )),
        }
    }

    async fn authorize_skill_mutation(
        &self,
        user_id: &str,
        detail: &RegisteredSkillDetail,
    ) -> Result<(), SkillRegistryError> {
        match detail.scope_kind {
            SkillScopeKind::System | SkillScopeKind::Extension => {
                Err(SkillRegistryError::Forbidden(
                    "system and extension skills are read-only; fork the skill to customize it"
                        .to_string(),
                ))
            }
            SkillScopeKind::Personal => {
                if detail.owner_user_id.as_deref() == Some(user_id) {
                    Ok(())
                } else {
                    Err(SkillRegistryError::NotFound)
                }
            }
            SkillScopeKind::Team => {
                let team_id = detail.owner_team_id.ok_or(SkillRegistryError::NotFound)?;
                if self.repo.is_team_member(user_id, team_id).await? {
                    Ok(())
                } else {
                    Err(SkillRegistryError::NotFound)
                }
            }
        }
    }
}

impl<R: SkillsRegistryRepository + Clone> SkillsRegistryService for SkillsRegistryServiceImpl<R> {
    fn for_bot(&self, bot: BotId) -> Self {
        let mut service = self.clone();
        // First-party bots have no owner to choose their skills.
        service.acting = (!bot_id::is_system_bot(bot)).then_some(bot);
        service
    }

    async fn list_skills(
        &self,
        user_id: &str,
        mut query: ListRegisteredSkillsQuery,
    ) -> Result<ListRegisteredSkillsResponse, SkillRegistryError> {
        self.ensure_seeded().await?;
        query.query = query
            .query
            .take()
            .map(|q| q.trim().to_string())
            .filter(|q| !q.is_empty());
        query.tag = query
            .tag
            .take()
            .map(|t| t.trim().to_ascii_lowercase())
            .filter(|t| !t.is_empty());
        let mut listed = self.repo.list_skills(user_id, &query).await?;
        let turned_off = self.turned_off().await?;
        listed.items.retain(|skill| !turned_off.contains(&skill.id));
        Ok(listed)
    }

    async fn create_skill(
        &self,
        user_id: &str,
        cmd: CreateRegisteredSkillCommand,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        self.ensure_seeded().await?;

        let target_scope = match (cmd.scope_kind, cmd.owner_team_id) {
            (Some(SkillScopeKind::System), _) | (Some(SkillScopeKind::Extension), _) => {
                return Err(SkillRegistryError::Forbidden(
                    "callers may only create personal or team skills".to_string(),
                ));
            }
            (Some(SkillScopeKind::Team), Some(team_id)) | (None, Some(team_id)) => {
                if !self.repo.is_team_member(user_id, team_id).await? {
                    return Err(SkillRegistryError::Forbidden(
                        "caller is not a member of the specified ownerTeamId".to_string(),
                    ));
                }
                SkillScopeKind::Team
            }
            (Some(SkillScopeKind::Team), None) => {
                return Err(SkillRegistryError::BadRequest(
                    "ownerTeamId is required when scopeKind is team".to_string(),
                ));
            }
            (Some(SkillScopeKind::Personal), Some(_)) => {
                return Err(SkillRegistryError::BadRequest(
                    "ownerTeamId must be omitted when scopeKind is personal".to_string(),
                ));
            }
            (Some(SkillScopeKind::Personal), None) | (None, None) => SkillScopeKind::Personal,
        };

        let forked_source = if let Some(source_id) = cmd.fork_from_skill_id {
            Some(self.usable_skill(user_id, source_id).await?)
        } else {
            None
        };

        let raw_title = match (&cmd.title, &forked_source) {
            (Some(title), _) => title.clone(),
            (None, Some(src)) => format!("{} (Fork)", src.title),
            (None, None) => {
                return Err(SkillRegistryError::BadRequest(
                    "title is required when creating a new skill".to_string(),
                ));
            }
        };
        let title = validate_non_empty_trimmed(&raw_title, "title", MAX_SKILL_TITLE_CHARS)?;

        let slug = match (&cmd.slug, &forked_source) {
            (Some(explicit_slug), _) => normalize_skill_slug(explicit_slug)?,
            (None, Some(src)) if cmd.title.is_none() => {
                normalize_skill_slug(&format!("{}-fork", src.slug))?
            }
            (None, _) => normalize_skill_slug(&title)?,
        };

        let description = match (&cmd.description, &forked_source) {
            (Some(desc), _) => validate_description(desc)?,
            (None, Some(src)) => src.description.clone(),
            (None, None) => String::new(),
        };

        let tags = match (cmd.tags, &forked_source) {
            (Some(explicit_tags), _) => normalize_tags(explicit_tags)?,
            (None, Some(src)) => src
                .tags
                .iter()
                .filter(|t| t.as_str() != "starter")
                .cloned()
                .collect(),
            (None, None) => Vec::new(),
        };

        let markdown_body = match (&cmd.markdown_body, &forked_source) {
            (Some(body), _) => validate_markdown_body(body)?,
            (None, Some(src)) => validate_markdown_body(&src.latest_markdown_body)?,
            (None, None) => {
                return Err(SkillRegistryError::BadRequest(
                    "markdownBody is required when creating a new skill".to_string(),
                ));
            }
        };

        let frontmatter_json = match (cmd.frontmatter_json, &forked_source) {
            (Some(fm), _) => validate_frontmatter_object(Some(fm), &markdown_body)?,
            (None, Some(src)) if cmd.markdown_body.is_none() => src.latest_frontmatter_json.clone(),
            (None, _) => validate_frontmatter_object(None, &markdown_body)?,
        };

        let content_sha256 = compute_markdown_sha256(&markdown_body);
        let record = NewSkillRecord {
            skill_id: Uuid::now_v7(),
            slug,
            scope_kind: target_scope,
            owner_user_id: (target_scope == SkillScopeKind::Personal).then(|| user_id.to_string()),
            owner_team_id: (target_scope == SkillScopeKind::Team)
                .then_some(cmd.owner_team_id)
                .flatten(),
            forked_from_skill_id: forked_source.map(|s| s.id),
            title,
            description,
            tags,
            revision_id: Uuid::now_v7(),
            content_sha256,
            markdown_body,
            frontmatter_json,
            created_by: user_id.to_string(),
        };

        let created = self.repo.insert_skill(&record).await?;
        tracing::info!(
            action = "skills.create",
            skill_id = %created.id,
            scope_kind = created.scope_kind.as_str(),
            revision_id = %created.latest_revision_id,
            "created registered skill"
        );
        Ok(created)
    }

    async fn get_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        self.ensure_seeded().await?;
        let detail = self.usable_skill(user_id, skill_id).await?;
        verify_markdown_sha256(&detail.latest_markdown_body, &detail.latest_content_sha256)?;
        Ok(detail)
    }

    async fn get_skill_by_id_or_slug(
        &self,
        user_id: &str,
        id_or_slug: &str,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        self.ensure_seeded().await?;
        let skill_id = self
            .resolve_skill_id_from_id_or_slug(user_id, None, Some(id_or_slug))
            .await?;
        self.get_skill(user_id, skill_id).await
    }

    async fn update_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        cmd: UpdateRegisteredSkillCommand,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        self.ensure_seeded().await?;
        let existing = self.usable_skill(user_id, skill_id).await?;
        if existing.archived_at.is_some() {
            return Err(SkillRegistryError::Conflict(
                "cannot update an archived skill".to_string(),
            ));
        }
        self.authorize_skill_mutation(user_id, &existing).await?;

        let slug = cmd.slug.as_deref().map(normalize_skill_slug).transpose()?;
        let title = cmd
            .title
            .as_deref()
            .map(|t| validate_non_empty_trimmed(t, "title", MAX_SKILL_TITLE_CHARS))
            .transpose()?;
        let description = cmd
            .description
            .as_deref()
            .map(validate_description)
            .transpose()?;
        let tags = cmd.tags.map(normalize_tags).transpose()?;

        let new_revision = if let Some(raw_markdown) = cmd.markdown_body {
            let markdown_body = validate_markdown_body(&raw_markdown)?;
            let frontmatter_json =
                validate_frontmatter_object(cmd.frontmatter_json, &markdown_body)?;
            let content_sha256 = compute_markdown_sha256(&markdown_body);
            Some(NewRevisionPayload {
                revision_id: Uuid::now_v7(),
                content_sha256,
                markdown_body,
                frontmatter_json,
                created_by: user_id.to_string(),
            })
        } else if let Some(explicit_fm) = cmd.frontmatter_json {
            let frontmatter_json =
                validate_frontmatter_object(Some(explicit_fm), &existing.latest_markdown_body)?;
            let content_sha256 = compute_markdown_sha256(&existing.latest_markdown_body);
            Some(NewRevisionPayload {
                revision_id: Uuid::now_v7(),
                content_sha256,
                markdown_body: existing.latest_markdown_body.clone(),
                frontmatter_json,
                created_by: user_id.to_string(),
            })
        } else {
            None
        };

        if slug.is_none()
            && title.is_none()
            && description.is_none()
            && tags.is_none()
            && new_revision.is_none()
        {
            return Ok(existing);
        }

        let updated = self
            .repo
            .update_skill(
                user_id,
                skill_id,
                &SkillUpdatePlan {
                    slug,
                    title,
                    description,
                    tags,
                    new_revision,
                },
            )
            .await?;
        tracing::info!(
            action = "skills.update",
            skill_id = %updated.id,
            latest_revision_number = updated.latest_revision_number,
            "updated registered skill"
        );
        Ok(updated)
    }

    async fn archive_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<ArchiveRegisteredSkillResponse, SkillRegistryError> {
        self.ensure_seeded().await?;
        let existing = self.usable_skill(user_id, skill_id).await?;
        self.authorize_skill_mutation(user_id, &existing).await?;
        let res = self.repo.archive_skill(user_id, skill_id).await?;
        tracing::info!(
            action = "skills.archive",
            skill_id = %skill_id,
            "archived registered skill"
        );
        Ok(res)
    }

    async fn toggle_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        cmd: ToggleRegisteredSkillCommand,
    ) -> Result<ToggleRegisteredSkillResponse, SkillRegistryError> {
        self.ensure_seeded().await?;
        let detail = self.usable_skill(user_id, skill_id).await?;
        if detail.archived_at.is_some() {
            return Err(SkillRegistryError::Conflict(
                "cannot toggle an archived skill".to_string(),
            ));
        }

        if let Some(team_id) = cmd.team_id
            && !self.repo.is_team_member(user_id, team_id).await?
        {
            return Err(SkillRegistryError::Forbidden(
                "caller is not a member of the specified teamId".to_string(),
            ));
        }

        if let Some(pinned_rev_id) = cmd.pinned_revision_id {
            let rev = self
                .repo
                .get_skill_revision(skill_id, pinned_rev_id)
                .await?
                .ok_or_else(|| {
                    SkillRegistryError::BadRequest(
                        "pinnedRevisionId does not belong to this skill".to_string(),
                    )
                })?;
            verify_markdown_sha256(&rev.markdown_body, &rev.content_sha256)?;
        }

        let toggled = self
            .repo
            .upsert_installation_toggle(
                user_id,
                skill_id,
                cmd.team_id,
                cmd.enabled,
                cmd.pinned_revision_id,
            )
            .await?;
        tracing::info!(
            action = "skills.toggle",
            skill_id = %skill_id,
            enabled = toggled.enabled,
            "toggled skill runtime installation state"
        );
        Ok(toggled)
    }

    async fn list_bindings(
        &self,
        user_id: &str,
        mut query: ListSkillBindingsQuery,
    ) -> Result<ListSkillBindingsResponse, SkillRegistryError> {
        self.ensure_seeded().await?;
        query.target_id = query
            .target_id
            .take()
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty());
        let items = self.repo.list_bindings(user_id, &query).await?;
        Ok(ListSkillBindingsResponse { items })
    }

    async fn create_binding(
        &self,
        user_id: &str,
        cmd: CreateSkillBindingCommand,
    ) -> Result<SkillBindingRecord, SkillRegistryError> {
        self.ensure_seeded().await?;
        let target_id = validate_non_empty_trimmed(&cmd.target_id, "targetId", 255)?;
        if !self
            .repo
            .can_manage_binding_target(user_id, cmd.target_kind, &target_id)
            .await?
        {
            return Err(SkillRegistryError::NotFound);
        }
        let detail = self.usable_skill(user_id, cmd.skill_id).await?;
        if detail.archived_at.is_some() {
            return Err(SkillRegistryError::Conflict(
                "cannot bind an archived skill".to_string(),
            ));
        }

        let revision_id = cmd.pinned_revision_id.unwrap_or(detail.latest_revision_id);
        let revision = self
            .repo
            .get_skill_revision(cmd.skill_id, revision_id)
            .await?
            .ok_or_else(|| {
                SkillRegistryError::BadRequest(
                    "pinnedRevisionId does not belong to this skill".to_string(),
                )
            })?;

        let verified_sha =
            verify_markdown_sha256(&revision.markdown_body, &revision.content_sha256)?;
        if let Some(expected_sha) = cmd.expected_sha256.as_deref() {
            verify_markdown_sha256(&revision.markdown_body, expected_sha)?;
        }

        let binding = self
            .repo
            .upsert_binding(
                user_id,
                cmd.target_kind,
                &target_id,
                cmd.skill_id,
                revision.id,
                &verified_sha,
            )
            .await?;
        tracing::info!(
            action = "skills.binding.create",
            binding_id = %binding.id,
            skill_id = %binding.skill_id,
            target_kind = binding.target_kind.as_str(),
            target_id = %binding.target_id,
            pinned_sha256 = %binding.pinned_sha256,
            "bound versioned skill revision"
        );
        Ok(binding)
    }

    async fn delete_binding(
        &self,
        user_id: &str,
        binding_id: Uuid,
    ) -> Result<DeleteSkillBindingResponse, SkillRegistryError> {
        self.ensure_seeded().await?;
        let deleted = self.repo.delete_binding(user_id, binding_id).await?;
        if !deleted {
            return Err(SkillRegistryError::NotFound);
        }
        tracing::info!(
            action = "skills.binding.delete",
            binding_id = %binding_id,
            "removed skill binding"
        );
        Ok(DeleteSkillBindingResponse {
            binding_id,
            deleted: true,
        })
    }

    async fn get_session_skills(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<SkillSessionState, SkillRegistryError> {
        self.ensure_seeded().await?;
        let clean_session_id = validate_non_empty_trimmed(session_id, "sessionId", 255)?;
        self.session_state(user_id, &clean_session_id).await
    }

    async fn load_session_skill(
        &self,
        user_id: &str,
        session_id: &str,
        cmd: SessionLoadSkillCommand,
    ) -> Result<SkillSessionState, SkillRegistryError> {
        self.ensure_seeded().await?;
        let clean_session_id = validate_non_empty_trimmed(session_id, "sessionId", 255)?;
        let skill_id = self
            .resolve_skill_id_from_id_or_slug(user_id, cmd.skill_id, cmd.slug.as_deref())
            .await?;
        let detail = self.usable_skill(user_id, skill_id).await?;
        if detail.archived_at.is_some() {
            return Err(SkillRegistryError::Conflict(
                "cannot load an archived skill into a session".to_string(),
            ));
        }

        let target_revision_id = cmd
            .revision_id
            .or(detail.pinned_revision_id)
            .unwrap_or(detail.latest_revision_id);
        let revision = self
            .repo
            .get_skill_revision(skill_id, target_revision_id)
            .await?
            .ok_or_else(|| {
                SkillRegistryError::BadRequest(
                    "revisionId does not belong to this skill".to_string(),
                )
            })?;
        verify_markdown_sha256(&revision.markdown_body, &revision.content_sha256)?;

        self.repo
            .append_session_journal(
                user_id,
                &clean_session_id,
                skill_id,
                revision.id,
                SkillSessionAction::Loaded,
                None,
            )
            .await?;

        self.session_state(user_id, &clean_session_id).await
    }

    async fn unload_session_skill(
        &self,
        user_id: &str,
        session_id: &str,
        cmd: SessionUnloadSkillCommand,
    ) -> Result<SkillSessionState, SkillRegistryError> {
        self.ensure_seeded().await?;
        let clean_session_id = validate_non_empty_trimmed(session_id, "sessionId", 255)?;
        let skill_id = self
            .resolve_skill_id_from_id_or_slug(user_id, cmd.skill_id, cmd.slug.as_deref())
            .await?;
        let detail = self.usable_skill(user_id, skill_id).await?;

        let current_state = self.session_state(user_id, &clean_session_id).await?;
        let revision_id = current_state
            .loaded_skills
            .iter()
            .find(|s| s.skill_id == skill_id)
            .map(|s| s.revision_id)
            .unwrap_or(detail.latest_revision_id);

        self.repo
            .append_session_journal(
                user_id,
                &clean_session_id,
                skill_id,
                revision_id,
                SkillSessionAction::Unloaded,
                None,
            )
            .await?;

        self.session_state(user_id, &clean_session_id).await
    }

    async fn list_routable_skills(
        &self,
        user_id: &str,
        limit: u16,
    ) -> Result<Vec<RoutableSkill>, SkillRegistryError> {
        self.ensure_seeded().await?;
        let mut routable = self
            .repo
            .list_routable_skills(user_id, i64::from(limit.max(1)))
            .await?;
        let turned_off = self.turned_off().await?;
        routable.retain(|skill| !turned_off.contains(&skill.id));
        Ok(routable)
    }

    async fn read_runtime_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<RuntimeSkillContent, SkillRegistryError> {
        self.ensure_seeded().await?;
        self.refuse_turned_off(skill_id).await?;
        let stored = self
            .repo
            .get_runtime_skill(user_id, skill_id)
            .await?
            .ok_or(SkillRegistryError::NotFound)?;
        verify_markdown_sha256(&stored.content.markdown_body, &stored.content_sha256)?;
        Ok(stored.content)
    }

    async fn record_routed_session_skills(
        &self,
        user_id: &str,
        session_id: &str,
        request_index: u32,
        skill_ids: &[Uuid],
    ) -> Result<SkillSessionState, SkillRegistryError> {
        self.ensure_seeded().await?;
        let clean_session_id = validate_non_empty_trimmed(session_id, "sessionId", 255)?;
        let request_index = i32::try_from(request_index).map_err(|_| {
            SkillRegistryError::BadRequest("requestIndex is out of range".to_string())
        })?;
        let turned_off = self.turned_off().await?;
        for skill_id in skill_ids.iter().filter(|id| !turned_off.contains(id)) {
            let Some(stored) = self.repo.get_runtime_skill(user_id, *skill_id).await? else {
                // Archived or no longer visible since it was routed.
                continue;
            };
            verify_markdown_sha256(&stored.content.markdown_body, &stored.content_sha256)?;
            self.repo
                .append_session_journal(
                    user_id,
                    &clean_session_id,
                    *skill_id,
                    stored.content.revision_id,
                    SkillSessionAction::Loaded,
                    Some(request_index),
                )
                .await?;
        }
        self.session_state(user_id, &clean_session_id).await
    }

    async fn resolve_bound_skills(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> Result<Vec<BoundSkill>, SkillRegistryError> {
        self.ensure_seeded().await?;
        let target_id = validate_non_empty_trimmed(target_id, "targetId", 255)?;
        let stored = self
            .repo
            .list_bound_skills(user_id, target_kind, &target_id)
            .await?;
        let turned_off = self.turned_off().await?;
        let mut bound = Vec::with_capacity(stored.len());
        for row in stored {
            if turned_off.contains(&row.skill.skill_id) {
                continue;
            }
            // The revision row and the binding's pin must both match the body;
            // a skill that does not is left out rather than run unverified.
            let verified = verify_markdown_sha256(&row.skill.markdown_body, &row.content_sha256)
                .and_then(|_| {
                    verify_markdown_sha256(&row.skill.markdown_body, &row.skill.pinned_sha256)
                });
            if let Err(error) = verified {
                tracing::warn!(
                    skill_id = %row.skill.skill_id,
                    target_kind = target_kind.as_str(),
                    error = %error,
                    "bound skill failed its digest check; leaving it out"
                );
                continue;
            }
            bound.push(row.skill);
        }
        Ok(bound)
    }

    async fn list_unimported_legacy_skills(
        &self,
        user_id: &str,
    ) -> Result<Vec<LegacySkillDocument>, SkillRegistryError> {
        self.repo
            .list_unimported_legacy_skills(user_id, LEGACY_IMPORT_BATCH)
            .await
    }

    async fn import_legacy_skill(
        &self,
        user_id: &str,
        document: LegacySkillDocument,
        markdown_body: String,
    ) -> Result<(), SkillRegistryError> {
        self.ensure_seeded().await?;
        let title: String = document
            .title
            .trim()
            .chars()
            .take(MAX_SKILL_TITLE_CHARS)
            .collect();
        let title = if title.is_empty() {
            "Imported skill".to_string()
        } else {
            title
        };
        let description: String = document
            .description
            .trim()
            .chars()
            .take(MAX_SKILL_DESCRIPTION_CHARS)
            .collect();
        let markdown_body = validate_markdown_body(&markdown_body)?;
        let frontmatter_json = validate_frontmatter_object(None, &markdown_body)?;
        let content_sha256 = compute_markdown_sha256(&markdown_body);
        let id_suffix = document.document_id.simple().to_string();
        let base_slug = normalize_skill_slug(&title).unwrap_or_else(|_| "skill".to_string());
        // A personal skill may already use the title's slug; the second try
        // adds the document id so the import still lands.
        for slug in [
            base_slug.clone(),
            format!("{base_slug}-{}", &id_suffix[..8]),
        ] {
            let record = NewSkillRecord {
                skill_id: document.document_id,
                slug,
                scope_kind: SkillScopeKind::Personal,
                owner_user_id: Some(user_id.to_string()),
                owner_team_id: None,
                forked_from_skill_id: None,
                title: title.clone(),
                description: description.clone(),
                tags: vec!["imported".to_string()],
                revision_id: Uuid::now_v7(),
                content_sha256: content_sha256.clone(),
                markdown_body: markdown_body.clone(),
                frontmatter_json: frontmatter_json.clone(),
                created_by: user_id.to_string(),
            };
            match self.repo.insert_skill(&record).await {
                Ok(_) => {
                    tracing::info!(
                        action = "skills.import_legacy",
                        skill_id = %document.document_id,
                        "imported a Drive skill document"
                    );
                    return Ok(());
                }
                Err(SkillRegistryError::Conflict(_)) => continue,
                Err(error) => return Err(error),
            }
        }
        // Both slugs are taken: another request imported it first.
        Ok(())
    }
}
