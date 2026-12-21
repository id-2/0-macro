//! Domain service implementation for skills.

#[cfg(any(test, feature = "test-utils"))]
#[doc(hidden)]
pub mod test;

mod skill_set;

use std::sync::Arc;

use bot_id::BotId;
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;

use crate::model::{ExtensionSkill, SkillContent, SkillError, SkillMatchType, SkillSummary};
use crate::ports::{
    BotSkillSetRepo, ExtensionSkillSource, SkillCatalog, SkillReader, SkillService,
};

/// Maximum number of skills returned from a single listing.
const LIST_LIMIT: u16 = 100;
/// Maximum number of the user's skills routing considers: eight Jev calls of
/// 32 questions (see [`crate::selection`]).
const ROUTABLE_LIMIT: u16 = 256;

/// Skill domain service over the skills registry, importing the user's Drive
/// skill documents into it the first time it lists or reads their skills.
#[derive(Debug, Clone)]
pub struct SkillServiceImpl<C, R> {
    catalog: C,
    legacy_reader: R,
    extensions: ExtensionSkills,
    skill_sets: SkillSets,
}

/// Every bot's skill set, and the bot whose set limits this service.
#[derive(Clone)]
struct SkillSets {
    repo: Arc<dyn BotSkillSetRepo>,
    acting: Option<BotId>,
}

impl std::fmt::Debug for SkillSets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SkillSets").field(&self.acting).finish()
    }
}

/// The second source of skills, when the host composes the extension platform.
#[derive(Clone, Default)]
struct ExtensionSkills(Option<Arc<dyn ExtensionSkillSource>>);

impl std::fmt::Debug for ExtensionSkills {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ExtensionSkills")
            .field(&self.0.is_some())
            .finish()
    }
}

impl<C, R> SkillServiceImpl<C, R> {
    /// Create a skill service over the registry, the Drive document reader
    /// that imports legacy skill documents, and the skill sets that limit it
    /// once it serves a bot.
    pub fn new(catalog: C, legacy_reader: R, skill_sets: Arc<dyn BotSkillSetRepo>) -> Self {
        Self {
            catalog,
            legacy_reader,
            extensions: ExtensionSkills::default(),
            skill_sets: SkillSets {
                repo: skill_sets,
                acting: None,
            },
        }
    }

    /// Also list and read the skills of the user's enabled extension packages.
    /// A user skill with the same name hides an extension skill.
    #[must_use]
    pub fn with_extension_skills(mut self, source: Arc<dyn ExtensionSkillSource>) -> Self {
        self.extensions = ExtensionSkills(Some(source));
        self
    }

    /// The extension skills of `user_id`. A failing source gives none, so the
    /// agent keeps its own skills.
    async fn extension_skills(&self, user_id: &RoxUserIdStr<'_>) -> Vec<ExtensionSkill> {
        let Some(source) = &self.extensions.0 else {
            return Vec::new();
        };
        let user_id = user_id.copied();
        match source.extension_skills(&user_id).await {
            Ok(skills) => skills,
            Err(error) => {
                tracing::warn!(error = %error, "extension skills are unavailable");
                Vec::new()
            }
        }
    }
}

impl<C: SkillCatalog, R: SkillReader> SkillServiceImpl<C, R> {
    /// Import the user's Drive skill documents not yet in the registry. A
    /// document that fails stays out and is tried again on the next listing.
    #[tracing::instrument(skip_all, fields(imported = tracing::field::Empty))]
    async fn import_legacy_skills(&self, user_id: &RoxUserIdStr<'_>) {
        let documents = match self.catalog.legacy_skill_documents(user_id).await {
            Ok(documents) => documents,
            Err(error) => {
                tracing::warn!(error = %error, "Drive skill documents could not be listed");
                return;
            }
        };
        let mut imported = 0_usize;
        for document in documents {
            let document_id = document.document_id;
            let result = async {
                let receipt = self.legacy_reader.authorize(user_id, document_id).await?;
                let markdown = self.legacy_reader.markdown(receipt).await?;
                self.catalog
                    .import_legacy_skill(user_id, document, markdown)
                    .await
            }
            .await;
            match result {
                Ok(()) => imported += 1,
                Err(error) => {
                    tracing::warn!(%document_id, error = %error, "Drive skill import failed");
                }
            }
        }
        tracing::Span::current().record("imported", imported);
    }

    /// The registry skills of `user_id` after importing their Drive skills.
    async fn registry_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        limit: u16,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        self.import_legacy_skills(user_id).await;
        self.catalog.list_skills(user_id, limit).await
    }

    /// The skill `user_id` can read under this id, whatever any bot's skill
    /// set says.
    async fn find_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> Result<SkillContent, SkillError> {
        if let Some(skill) = self.catalog.read_skill(user_id, document_id).await? {
            return Ok(skill);
        }
        if let Some(skill) = self
            .extension_skills(user_id)
            .await
            .into_iter()
            .find(|skill| skill.id == document_id)
        {
            return Ok(SkillContent {
                document_id,
                name: skill.name,
                content: skill.markdown,
            });
        }
        // An id from before the registry: the Drive document it names is
        // imported under that id, then read like any other skill.
        self.import_legacy_skills(user_id).await;
        self.catalog
            .read_skill(user_id, document_id)
            .await?
            .ok_or(SkillError::NotASkill)
    }
}

fn extension_summary(skill: &ExtensionSkill) -> SkillSummary {
    SkillSummary {
        document_id: skill.id,
        name: format!("{} ({})", skill.name, skill.package_id),
        description: Some(skill.description.clone()),
        updated_at: None,
    }
}

/// Extension skills whose name no listed user skill has.
fn unshadowed<'a>(
    extension: &'a [ExtensionSkill],
    user: &'a [SkillSummary],
) -> impl Iterator<Item = &'a ExtensionSkill> + 'a {
    extension.iter().filter(move |skill| {
        !user
            .iter()
            .any(|own| own.name.trim().eq_ignore_ascii_case(skill.name.trim()))
    })
}

fn sort_most_recently_updated_first(skills: &mut [SkillSummary]) {
    skills.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.document_id.cmp(&b.document_id))
    });
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Matches a skill name against a query: the query tokens must appear as
/// an adjacent run of name tokens. [`SkillMatchType::Partial`] additionally
/// lets the final query token match a name-token prefix.
fn name_matches(name: &str, query: &str, match_type: SkillMatchType) -> bool {
    let name_tokens = tokenize(name);
    let query_tokens = tokenize(query);
    if query_tokens.is_empty() || query_tokens.len() > name_tokens.len() {
        return false;
    }

    (0..=name_tokens.len() - query_tokens.len()).any(|start| {
        query_tokens
            .iter()
            .enumerate()
            .all(|(offset, query_token)| {
                let name_token = &name_tokens[start + offset];
                let is_last = offset == query_tokens.len() - 1;
                match match_type {
                    SkillMatchType::Exact => name_token == query_token,
                    SkillMatchType::Partial if is_last => name_token.starts_with(query_token),
                    SkillMatchType::Partial => name_token == query_token,
                }
            })
    })
}

impl<C: SkillCatalog, R: SkillReader> SkillService for SkillServiceImpl<C, R> {
    #[tracing::instrument(skip(self), err)]
    async fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> Result<SkillContent, SkillError> {
        if self.acting_turned_off().await?.contains(&document_id) {
            return Err(SkillError::TurnedOff);
        }
        self.find_skill(user_id, document_id).await
    }

    #[tracing::instrument(skip(self), err)]
    async fn search_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        query: &str,
        match_type: SkillMatchType,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let query = query.trim();
        if query.is_empty() {
            return Err(SkillError::InvalidRequest(
                "query must not be empty".to_string(),
            ));
        }

        let listed = self.registry_skills(user_id, ROUTABLE_LIMIT).await?;
        let extension = self.extension_skills(user_id).await;
        let found_extension: Vec<SkillSummary> = unshadowed(&extension, &listed)
            .filter(|skill| name_matches(&skill.name, query, match_type))
            .map(extension_summary)
            .collect();
        let mut skills: Vec<SkillSummary> = listed
            .into_iter()
            .filter(|skill| name_matches(&skill.name, query, match_type))
            .collect();
        skills.extend(found_extension);
        self.leave_out_turned_off(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);
        Ok(skills)
    }

    #[tracing::instrument(skip(self), err)]
    async fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let mut skills = self.registry_skills(user_id, LIST_LIMIT).await?;
        let extension = self.extension_skills(user_id).await;
        let listed: Vec<SkillSummary> = unshadowed(&extension, &skills)
            .map(extension_summary)
            .collect();
        skills.extend(listed);
        self.leave_out_turned_off(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);
        Ok(skills)
    }

    #[tracing::instrument(skip(self), err)]
    async fn list_routable_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let mut skills = self.registry_skills(user_id, ROUTABLE_LIMIT).await?;
        self.leave_out_turned_off(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);
        Ok(skills)
    }
}
