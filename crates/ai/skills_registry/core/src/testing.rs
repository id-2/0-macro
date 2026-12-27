//! In-memory [`SkillsRegistryRepository`] for the service and adapter tests.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    models::{
        ArchiveRegisteredSkillResponse, BoundSkill, LegacySkillDocument, ListRegisteredSkillsQuery,
        ListRegisteredSkillsResponse, ListSkillBindingsQuery, RegisteredSkillDetail,
        RegisteredSkillSummary, RoutableSkill, RuntimeSkillContent, SkillBindingRecord,
        SkillBindingTargetKind, SkillRegistryError, SkillRevisionRecord, SkillScopeKind,
        SkillSessionAction, SkillSessionJournalEntry, ToggleRegisteredSkillResponse,
    },
    ports::{
        NewRevisionBody, NewSkillRecord, SkillUpdatePlan, SkillsRegistryRepository,
        StoredBoundSkill, StoredRuntimeSkill, StoredSessionJournalRow,
    },
    starter_catalog::StarterSkillSeed,
};

#[derive(Clone, Default)]
struct FakeState {
    skills: HashMap<Uuid, StoredSkill>,
    revisions: HashMap<Uuid, SkillRevisionRecord>,
    user_toggles: HashMap<(String, Uuid), (bool, Option<Uuid>, DateTime<Utc>)>,
    team_toggles: HashMap<(Uuid, Uuid), (bool, Option<Uuid>, DateTime<Utc>)>,
    bindings: HashMap<Uuid, SkillBindingRecord>,
    session_journal: Vec<(String, SkillSessionJournalEntry)>,
    team_memberships: HashSet<(String, Uuid)>,
    binding_targets: HashSet<(String, SkillBindingTargetKind, String)>,
    legacy_documents: Vec<(String, LegacySkillDocument)>,
}

#[derive(Clone)]
struct StoredSkill {
    id: Uuid,
    slug: String,
    scope_kind: SkillScopeKind,
    owner_user_id: Option<String>,
    owner_team_id: Option<Uuid>,
    extension_package_id: Option<String>,
    forked_from_skill_id: Option<Uuid>,
    title: String,
    description: String,
    tags: Vec<String>,
    latest_revision_id: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    archived_at: Option<DateTime<Utc>>,
}

/// Skills repository kept in memory.
#[derive(Clone, Default)]
pub struct InMemorySkillsRepo {
    state: Arc<Mutex<FakeState>>,
}

impl InMemorySkillsRepo {
    /// Make `user_id` a member of `team_id`.
    pub fn add_team_member(&self, user_id: &str, team_id: Uuid) {
        self.state
            .lock()
            .unwrap()
            .team_memberships
            .insert((user_id.to_string(), team_id));
    }

    /// Let `user_id` manage the agent, routine, or teammate `target_id`.
    pub fn add_binding_target(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) {
        self.state.lock().unwrap().binding_targets.insert((
            user_id.to_string(),
            target_kind,
            target_id.to_string(),
        ));
    }

    /// Give `user_id` a Drive skill document to import.
    pub fn add_legacy_document(&self, user_id: &str, document: LegacySkillDocument) {
        self.state
            .lock()
            .unwrap()
            .legacy_documents
            .push((user_id.to_string(), document));
    }

    /// The caller's pinned revision, else the latest, of a visible live skill.
    fn runtime_revision<'a>(
        state: &'a FakeState,
        user_id: &str,
        skill: &StoredSkill,
    ) -> Option<&'a SkillRevisionRecord> {
        if skill.archived_at.is_some() || !Self::is_visible(state, user_id, skill) {
            return None;
        }
        let (_, pinned) = Self::effective_install(state, user_id, skill);
        state
            .revisions
            .get(&pinned.unwrap_or(skill.latest_revision_id))
    }

    /// Overwrite a revision's stored digest.
    pub fn corrupt_revision_sha(&self, revision_id: Uuid, bad_sha: &str) {
        if let Some(rev) = self.state.lock().unwrap().revisions.get_mut(&revision_id) {
            rev.content_sha256 = bad_sha.to_string();
        }
    }

    fn is_visible(state: &FakeState, user_id: &str, skill: &StoredSkill) -> bool {
        match skill.scope_kind {
            SkillScopeKind::System | SkillScopeKind::Extension => true,
            SkillScopeKind::Personal => skill.owner_user_id.as_deref() == Some(user_id),
            SkillScopeKind::Team => skill
                .owner_team_id
                .is_some_and(|tid| state.team_memberships.contains(&(user_id.to_string(), tid))),
        }
    }

    /// A team's skill, for a person who is not in that team any more.
    fn left_owning_team(state: &FakeState, user_id: &str, skill: &StoredSkill) -> bool {
        skill.scope_kind == SkillScopeKind::Team && !Self::is_visible(state, user_id, skill)
    }

    fn effective_install(
        state: &FakeState,
        user_id: &str,
        skill: &StoredSkill,
    ) -> (bool, Option<Uuid>) {
        if let Some((enabled, pinned, _)) = state.user_toggles.get(&(user_id.to_string(), skill.id))
        {
            return (*enabled, *pinned);
        }
        if let Some(team_id) = skill.owner_team_id
            && let Some((enabled, pinned, _)) = state.team_toggles.get(&(team_id, skill.id))
        {
            return (*enabled, *pinned);
        }
        (true, None)
    }

    fn build_summary(
        state: &FakeState,
        user_id: &str,
        skill: &StoredSkill,
    ) -> RegisteredSkillSummary {
        let latest_rev = state
            .revisions
            .get(&skill.latest_revision_id)
            .expect("latest revision exists");
        let (enabled, pinned_revision_id) = Self::effective_install(state, user_id, skill);
        let active_bindings_count = state
            .bindings
            .values()
            .filter(|b| b.skill_id == skill.id)
            .count() as i64;

        RegisteredSkillSummary {
            id: skill.id,
            slug: skill.slug.clone(),
            scope_kind: skill.scope_kind,
            owner_user_id: skill.owner_user_id.clone(),
            owner_team_id: skill.owner_team_id,
            extension_package_id: skill.extension_package_id.clone(),
            forked_from_skill_id: skill.forked_from_skill_id,
            title: skill.title.clone(),
            description: skill.description.clone(),
            tags: skill.tags.clone(),
            latest_revision_id: latest_rev.id,
            latest_revision_number: latest_rev.revision_number,
            latest_content_sha256: latest_rev.content_sha256.clone(),
            enabled,
            pinned_revision_id,
            active_bindings_count,
            created_at: skill.created_at,
            updated_at: skill.updated_at,
            archived_at: skill.archived_at,
        }
    }

    fn build_detail(
        state: &FakeState,
        user_id: &str,
        skill: &StoredSkill,
    ) -> RegisteredSkillDetail {
        let summary = Self::build_summary(state, user_id, skill);
        let latest_rev = state
            .revisions
            .get(&skill.latest_revision_id)
            .expect("latest revision exists");
        let mut revisions: Vec<SkillRevisionRecord> = state
            .revisions
            .values()
            .filter(|r| r.skill_id == skill.id)
            .cloned()
            .collect();
        revisions.sort_by(|a, b| b.revision_number.cmp(&a.revision_number));

        let mut bindings: Vec<SkillBindingRecord> = state
            .bindings
            .values()
            .filter(|b| b.skill_id == skill.id)
            .cloned()
            .collect();
        bindings.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        RegisteredSkillDetail {
            id: summary.id,
            slug: summary.slug,
            scope_kind: summary.scope_kind,
            owner_user_id: summary.owner_user_id,
            owner_team_id: summary.owner_team_id,
            extension_package_id: summary.extension_package_id,
            forked_from_skill_id: summary.forked_from_skill_id,
            title: summary.title,
            description: summary.description,
            tags: summary.tags,
            latest_revision_id: summary.latest_revision_id,
            latest_revision_number: summary.latest_revision_number,
            latest_content_sha256: summary.latest_content_sha256,
            latest_markdown_body: latest_rev.markdown_body.clone(),
            latest_frontmatter_json: latest_rev.frontmatter_json.clone(),
            enabled: summary.enabled,
            pinned_revision_id: summary.pinned_revision_id,
            active_bindings_count: summary.active_bindings_count,
            revisions,
            bindings,
            created_at: summary.created_at,
            updated_at: summary.updated_at,
            archived_at: summary.archived_at,
        }
    }
}

impl SkillsRegistryRepository for InMemorySkillsRepo {
    async fn ensure_starter_skills(
        &self,
        seeds: &[StarterSkillSeed],
    ) -> Result<(), SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        for seed in seeds {
            if let Some(existing) = state.skills.get(&seed.skill_id) {
                let latest = existing.latest_revision_id;
                let changed = state
                    .revisions
                    .get(&latest)
                    .is_some_and(|rev| rev.content_sha256 != seed.content_sha256);
                if changed {
                    let number = state
                        .revisions
                        .values()
                        .filter(|rev| rev.skill_id == seed.skill_id)
                        .map(|rev| rev.revision_number)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    state.revisions.insert(
                        seed.revision_id,
                        SkillRevisionRecord {
                            id: seed.revision_id,
                            skill_id: seed.skill_id,
                            revision_number: number,
                            content_sha256: seed.content_sha256.clone(),
                            markdown_body: seed.markdown_body.clone(),
                            frontmatter_json: seed.frontmatter_json.clone(),
                            created_by: "system".to_string(),
                            created_at: Utc::now(),
                        },
                    );
                    if let Some(skill) = state.skills.get_mut(&seed.skill_id) {
                        skill.latest_revision_id = seed.revision_id;
                        skill.description = seed.description.clone();
                        skill.updated_at = Utc::now();
                    }
                }
                continue;
            }
            state.revisions.insert(
                seed.revision_id,
                SkillRevisionRecord {
                    id: seed.revision_id,
                    skill_id: seed.skill_id,
                    revision_number: 1,
                    content_sha256: seed.content_sha256.clone(),
                    markdown_body: seed.markdown_body.to_string(),
                    frontmatter_json: seed.frontmatter_json.clone(),
                    created_by: "system".to_string(),
                    created_at: seed.seeded_at,
                },
            );
            state.skills.insert(
                seed.skill_id,
                StoredSkill {
                    id: seed.skill_id,
                    slug: seed.slug.to_string(),
                    scope_kind: SkillScopeKind::System,
                    owner_user_id: None,
                    owner_team_id: None,
                    extension_package_id: None,
                    forked_from_skill_id: None,
                    title: seed.title.to_string(),
                    description: seed.description.to_string(),
                    tags: seed.tags.clone(),
                    latest_revision_id: seed.revision_id,
                    created_at: seed.seeded_at,
                    updated_at: seed.seeded_at,
                    archived_at: None,
                },
            );
        }
        Ok(())
    }

    async fn is_team_member(
        &self,
        user_id: &str,
        team_id: Uuid,
    ) -> Result<bool, SkillRegistryError> {
        Ok(self
            .state
            .lock()
            .unwrap()
            .team_memberships
            .contains(&(user_id.to_string(), team_id)))
    }

    async fn list_skills(
        &self,
        user_id: &str,
        query: &ListRegisteredSkillsQuery,
    ) -> Result<ListRegisteredSkillsResponse, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let include_archived = query.include_archived.unwrap_or(false);
        let q_lower = query.query.as_ref().map(|q| q.to_lowercase());
        let mut items: Vec<RegisteredSkillSummary> = state
            .skills
            .values()
            .filter(|s| Self::is_visible(&state, user_id, s))
            .filter(|s| include_archived || s.archived_at.is_none())
            .filter(|s| query.scope_kind.is_none_or(|sk| s.scope_kind == sk))
            .filter(|s| query.team_id.is_none_or(|tid| s.owner_team_id == Some(tid)))
            .filter(|s| {
                query
                    .tag
                    .as_ref()
                    .is_none_or(|tag| s.tags.iter().any(|t| t == tag))
            })
            .filter(|s| {
                q_lower.as_ref().is_none_or(|needle| {
                    s.title.to_lowercase().contains(needle)
                        || s.slug.to_lowercase().contains(needle)
                        || s.description.to_lowercase().contains(needle)
                        || s.tags.iter().any(|t| t.contains(needle))
                })
            })
            .map(|s| Self::build_summary(&state, user_id, s))
            .filter(|s| !query.enabled_only.unwrap_or(false) || s.enabled)
            .collect();

        items.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(ListRegisteredSkillsResponse { items })
    }

    async fn get_skill_detail(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<Option<RegisteredSkillDetail>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let Some(skill) = state.skills.get(&skill_id) else {
            return Ok(None);
        };
        if !Self::is_visible(&state, user_id, skill) {
            return Ok(None);
        }
        Ok(Some(Self::build_detail(&state, user_id, skill)))
    }

    async fn resolve_accessible_skill_by_slug(
        &self,
        user_id: &str,
        slug: &str,
    ) -> Result<Option<Uuid>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let mut candidates: Vec<&StoredSkill> = state
            .skills
            .values()
            .filter(|s| s.archived_at.is_none() && s.slug == slug)
            .filter(|s| Self::is_visible(&state, user_id, s))
            .collect();
        candidates.sort_by_key(|s| match s.scope_kind {
            SkillScopeKind::Personal => 0,
            SkillScopeKind::Team => 1,
            SkillScopeKind::Extension => 2,
            SkillScopeKind::System => 3,
        });
        Ok(candidates.first().map(|s| s.id))
    }

    async fn insert_skill(
        &self,
        record: &NewSkillRecord,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let duplicate = state.skills.values().any(|s| {
            s.archived_at.is_none()
                && s.slug == record.slug
                && s.scope_kind == record.scope_kind
                && s.owner_user_id == record.owner_user_id
                && s.owner_team_id == record.owner_team_id
        });
        if duplicate {
            return Err(SkillRegistryError::Conflict(format!(
                "skill slug `{}` already exists in this scope",
                record.slug
            )));
        }

        let now = Utc::now();
        state.revisions.insert(
            record.revision_id,
            SkillRevisionRecord {
                id: record.revision_id,
                skill_id: record.skill_id,
                revision_number: 1,
                content_sha256: record.content_sha256.clone(),
                markdown_body: record.markdown_body.clone(),
                frontmatter_json: record.frontmatter_json.clone(),
                created_by: record.created_by.clone(),
                created_at: now,
            },
        );
        let stored = StoredSkill {
            id: record.skill_id,
            slug: record.slug.clone(),
            scope_kind: record.scope_kind,
            owner_user_id: record.owner_user_id.clone(),
            owner_team_id: record.owner_team_id,
            extension_package_id: None,
            forked_from_skill_id: record.forked_from_skill_id,
            title: record.title.clone(),
            description: record.description.clone(),
            tags: record.tags.clone(),
            latest_revision_id: record.revision_id,
            created_at: now,
            updated_at: now,
            archived_at: None,
        };
        state.skills.insert(record.skill_id, stored.clone());
        Ok(Self::build_detail(&state, &record.created_by, &stored))
    }

    async fn update_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        plan: &SkillUpdatePlan,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let current_max_rev = state
            .revisions
            .values()
            .filter(|r| r.skill_id == skill_id)
            .map(|r| r.revision_number)
            .max()
            .unwrap_or(0);
        let now = Utc::now();

        let new_rev_id = if let Some(rev) = &plan.new_revision {
            let (markdown_body, content_sha256) = match &rev.body {
                NewRevisionBody::Replaced {
                    markdown_body,
                    content_sha256,
                } => (markdown_body.clone(), content_sha256.clone()),
                NewRevisionBody::Latest => {
                    let latest_id = state
                        .skills
                        .get(&skill_id)
                        .ok_or(SkillRegistryError::NotFound)?
                        .latest_revision_id;
                    let latest = &state.revisions[&latest_id];
                    (latest.markdown_body.clone(), latest.content_sha256.clone())
                }
            };
            state.revisions.insert(
                rev.revision_id,
                SkillRevisionRecord {
                    id: rev.revision_id,
                    skill_id,
                    revision_number: current_max_rev + 1,
                    content_sha256,
                    markdown_body,
                    frontmatter_json: rev.frontmatter_json.clone(),
                    created_by: rev.created_by.clone(),
                    created_at: now,
                },
            );
            Some(rev.revision_id)
        } else {
            None
        };

        let skill = state
            .skills
            .get_mut(&skill_id)
            .ok_or(SkillRegistryError::NotFound)?;
        if let Some(slug) = &plan.slug {
            skill.slug = slug.clone();
        }
        if let Some(title) = &plan.title {
            skill.title = title.clone();
        }
        if let Some(desc) = &plan.description {
            skill.description = desc.clone();
        }
        if let Some(tags) = &plan.tags {
            skill.tags = tags.clone();
        }
        if let Some(rev_id) = new_rev_id {
            skill.latest_revision_id = rev_id;
        }
        skill.updated_at = now;
        let cloned = skill.clone();
        Ok(Self::build_detail(&state, user_id, &cloned))
    }

    async fn archive_skill(
        &self,
        _user_id: &str,
        skill_id: Uuid,
    ) -> Result<ArchiveRegisteredSkillResponse, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let skill = state
            .skills
            .get_mut(&skill_id)
            .ok_or(SkillRegistryError::NotFound)?;
        let now = Utc::now();
        skill.archived_at = Some(now);
        skill.updated_at = now;
        Ok(ArchiveRegisteredSkillResponse {
            skill_id,
            archived_at: now,
        })
    }

    async fn upsert_installation_toggle(
        &self,
        user_id: &str,
        skill_id: Uuid,
        team_id: Option<Uuid>,
        enabled: bool,
        pinned_revision_id: Option<Uuid>,
    ) -> Result<ToggleRegisteredSkillResponse, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let now = Utc::now();
        if let Some(tid) = team_id {
            state
                .team_toggles
                .insert((tid, skill_id), (enabled, pinned_revision_id, now));
        } else {
            state.user_toggles.insert(
                (user_id.to_string(), skill_id),
                (enabled, pinned_revision_id, now),
            );
        }
        Ok(ToggleRegisteredSkillResponse {
            skill_id,
            enabled,
            pinned_revision_id,
            updated_at: now,
        })
    }

    async fn get_skill_revision(
        &self,
        skill_id: Uuid,
        revision_id: Uuid,
    ) -> Result<Option<SkillRevisionRecord>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .revisions
            .get(&revision_id)
            .filter(|r| r.skill_id == skill_id)
            .cloned())
    }

    async fn list_bindings(
        &self,
        user_id: &str,
        query: &ListSkillBindingsQuery,
    ) -> Result<Vec<SkillBindingRecord>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let mut items: Vec<SkillBindingRecord> = state
            .bindings
            .values()
            .filter(|b| {
                state
                    .skills
                    .get(&b.skill_id)
                    .is_some_and(|s| Self::is_visible(&state, user_id, s))
            })
            .filter(|b| query.target_kind.is_none_or(|tk| b.target_kind == tk))
            .filter(|b| {
                query
                    .target_id
                    .as_deref()
                    .is_none_or(|tid| b.target_id == tid)
            })
            .filter(|b| query.skill_id.is_none_or(|sid| b.skill_id == sid))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(items)
    }

    async fn upsert_binding(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
        skill_id: Uuid,
        pinned_revision_id: Uuid,
        pinned_sha256: &str,
    ) -> Result<SkillBindingRecord, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let skill = state
            .skills
            .get(&skill_id)
            .ok_or(SkillRegistryError::NotFound)?
            .clone();
        let rev = state
            .revisions
            .get(&pinned_revision_id)
            .ok_or(SkillRegistryError::NotFound)?
            .clone();
        let existing_id = state
            .bindings
            .values()
            .find(|b| {
                b.target_kind == target_kind && b.target_id == target_id && b.skill_id == skill_id
            })
            .map(|b| b.id);
        let id = existing_id.unwrap_or_else(Uuid::now_v7);
        let now = Utc::now();
        let record = SkillBindingRecord {
            id,
            target_kind,
            target_id: target_id.to_string(),
            skill_id,
            skill_slug: skill.slug,
            skill_title: skill.title,
            pinned_revision_id,
            pinned_revision_number: rev.revision_number,
            pinned_sha256: pinned_sha256.to_string(),
            created_by: user_id.to_string(),
            created_at: now,
        };
        state.bindings.insert(id, record.clone());
        Ok(record)
    }

    async fn delete_binding(
        &self,
        user_id: &str,
        binding_id: Uuid,
    ) -> Result<bool, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let Some(existing) = state.bindings.get(&binding_id) else {
            return Ok(false);
        };
        let visible = state
            .skills
            .get(&existing.skill_id)
            .is_some_and(|s| Self::is_visible(&state, user_id, s));
        if !visible {
            return Ok(false);
        }
        state.bindings.remove(&binding_id);
        Ok(true)
    }

    async fn append_session_journal(
        &self,
        user_id: &str,
        session_id: &str,
        skill_id: Uuid,
        revision_id: Uuid,
        action: SkillSessionAction,
        request_index: Option<i32>,
    ) -> Result<SkillSessionJournalEntry, SkillRegistryError> {
        let mut state = self.state.lock().unwrap();
        let entry = SkillSessionJournalEntry {
            id: Uuid::now_v7(),
            session_id: session_id.to_string(),
            skill_id,
            revision_id,
            action,
            request_index,
            created_at: Utc::now(),
        };
        state
            .session_journal
            .push((user_id.to_string(), entry.clone()));
        Ok(entry)
    }

    async fn list_unimported_legacy_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<LegacySkillDocument>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        Ok(state
            .legacy_documents
            .iter()
            .rev()
            .filter(|(owner, doc)| owner == user_id && !state.skills.contains_key(&doc.document_id))
            .take(usize::try_from(limit).unwrap_or(0))
            .map(|(_, doc)| doc.clone())
            .collect())
    }

    async fn list_session_journal_rows(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<Vec<StoredSessionJournalRow>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let mut rows = Vec::new();
        for (actor, entry) in &state.session_journal {
            if actor != user_id || entry.session_id != session_id {
                continue;
            }
            let Some(skill) = state.skills.get(&entry.skill_id) else {
                continue;
            };
            let Some(rev) = state.revisions.get(&entry.revision_id) else {
                continue;
            };
            let (runtime_enabled, _) = Self::effective_install(&state, user_id, skill);
            rows.push(StoredSessionJournalRow {
                entry: entry.clone(),
                slug: skill.slug.clone(),
                title: skill.title.clone(),
                description: skill.description.clone(),
                scope_kind: skill.scope_kind,
                revision_number: rev.revision_number,
                content_sha256: rev.content_sha256.clone(),
                markdown_body: rev.markdown_body.clone(),
                runtime_enabled,
                is_unavailable: skill.archived_at.is_some()
                    || Self::left_owning_team(&state, user_id, skill),
            });
        }
        Ok(rows)
    }

    async fn list_routable_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<RoutableSkill>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let mut skills: Vec<RoutableSkill> = state
            .skills
            .values()
            .filter(|s| s.archived_at.is_none() && Self::is_visible(&state, user_id, s))
            .filter(|s| Self::effective_install(&state, user_id, s).0)
            .map(|s| RoutableSkill {
                id: s.id,
                slug: s.slug.clone(),
                title: s.title.clone(),
                description: s.description.clone(),
                updated_at: s.updated_at,
            })
            .collect();
        skills.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        skills.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(skills)
    }

    async fn get_runtime_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<Option<StoredRuntimeSkill>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let Some(skill) = state.skills.get(&skill_id) else {
            return Ok(None);
        };
        Ok(
            Self::runtime_revision(&state, user_id, skill).map(|rev| StoredRuntimeSkill {
                content: RuntimeSkillContent {
                    skill_id,
                    slug: skill.slug.clone(),
                    title: skill.title.clone(),
                    revision_id: rev.id,
                    markdown_body: rev.markdown_body.clone(),
                },
                content_sha256: rev.content_sha256.clone(),
            }),
        )
    }

    async fn list_bound_skills(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> Result<Vec<StoredBoundSkill>, SkillRegistryError> {
        let state = self.state.lock().unwrap();
        let mut bindings: Vec<&SkillBindingRecord> = state
            .bindings
            .values()
            .filter(|b| b.target_kind == target_kind && b.target_id == target_id)
            .collect();
        bindings.sort_by_key(|b| b.created_at);
        Ok(bindings
            .into_iter()
            .filter_map(|b| {
                let skill = state.skills.get(&b.skill_id)?;
                if skill.archived_at.is_some()
                    || Self::left_owning_team(&state, user_id, skill)
                    || !Self::effective_install(&state, user_id, skill).0
                {
                    return None;
                }
                let rev = state.revisions.get(&b.pinned_revision_id)?;
                Some(StoredBoundSkill {
                    skill: BoundSkill {
                        skill_id: skill.id,
                        slug: skill.slug.clone(),
                        title: skill.title.clone(),
                        revision_id: rev.id,
                        pinned_sha256: b.pinned_sha256.clone(),
                        markdown_body: rev.markdown_body.clone(),
                    },
                    content_sha256: rev.content_sha256.clone(),
                })
            })
            .collect())
    }

    async fn can_manage_binding_target(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> Result<bool, SkillRegistryError> {
        Ok(self.state.lock().unwrap().binding_targets.contains(&(
            user_id.to_string(),
            target_kind,
            target_id.to_string(),
        )))
    }
}
