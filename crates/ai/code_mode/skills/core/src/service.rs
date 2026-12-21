//! Domain service implementation for skills.

#[cfg(any(test, feature = "test-utils"))]
#[doc(hidden)]
pub mod test;

mod skill_set;

use std::sync::Arc;

use bot_id::BotId;
use entity_access_core::models::{EntityAccessReceipt, ViewAccessLevel};
use rox_user_id::cowlike::CowLike;
use rox_user_id::user_id::RoxUserIdStr;

use crate::model::{ExtensionSkill, SkillContent, SkillError, SkillMatchType, SkillSummary};
use crate::ports::{
    BotSkillSetRepo, ExtensionSkillSource, SkillLister, SkillReader, SkillSearcher, SkillService,
};

/// Maximum number of skills returned from a single listing.
const LIST_LIMIT: u16 = 100;
/// Maximum number of the user's skills routing considers: eight Jev calls of
/// 32 questions (see [`crate::selection`]).
const ROUTABLE_LIMIT: u16 = 256;

/// Skill domain service backed by discovery and authorized document reading ports.
#[derive(Debug, Clone)]
pub struct SkillServiceImpl<S, L, R> {
    searcher: S,
    lister: L,
    reader: R,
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

/// A skill the user can read, before its document's markdown is fetched.
enum FoundSkill {
    /// A built-in or extension skill, whose instructions are at hand.
    Ready(SkillContent),
    /// A skill document, by its name and proof of access.
    Document(String, EntityAccessReceipt<ViewAccessLevel>),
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

impl<S, L, R> SkillServiceImpl<S, L, R> {
    /// Create a skill service from discovery and document reading capabilities,
    /// and the skill sets that limit it once it serves a bot.
    pub fn new(searcher: S, lister: L, reader: R, skill_sets: Arc<dyn BotSkillSetRepo>) -> Self {
        Self {
            searcher,
            lister,
            reader,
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

fn system_skill_summaries() -> impl Iterator<Item = SkillSummary> {
    system_skills::SYSTEM_SKILLS
        .iter()
        .map(|skill| SkillSummary {
            document_id: skill.id(),
            name: skill.name.to_string(),
            description: None,
            updated_at: None,
        })
}

fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Matches a system skill name against a query with the same semantics the
/// search service applies to skill documents: the query tokens must appear as
/// an adjacent run of name tokens. [`SkillMatchType::Partial`] additionally
/// lets the final query token match a name-token prefix.
fn system_skill_name_matches(name: &str, query: &str, match_type: SkillMatchType) -> bool {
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

impl<S: SkillSearcher, L: SkillLister, R: SkillReader> SkillService for SkillServiceImpl<S, L, R> {
    #[tracing::instrument(skip(self), err)]
    async fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> Result<SkillContent, SkillError> {
        if self.acting_turned_off().await?.contains(&document_id) {
            return Err(SkillError::TurnedOff);
        }

        match self.find_skill(user_id, document_id).await? {
            FoundSkill::Ready(content) => Ok(content),
            FoundSkill::Document(name, receipt) => Ok(SkillContent {
                document_id,
                name,
                content: self.reader.markdown(receipt).await?,
            }),
        }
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

        let mut skills = self
            .searcher
            .search_skills_by_name(user_id, query, match_type)
            .await?;
        let extension = self.extension_skills(user_id).await;
        let found: Vec<SkillSummary> = unshadowed(&extension, &skills)
            .filter(|skill| system_skill_name_matches(&skill.name, query, match_type))
            .map(extension_summary)
            .collect();
        skills.extend(found);

        // System skills are static, so they are matched here rather than by
        // the search backend.
        skills.extend(
            system_skill_summaries()
                .filter(|skill| system_skill_name_matches(&skill.name, query, match_type)),
        );

        self.leave_out_turned_off(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);

        Ok(skills)
    }

    #[tracing::instrument(skip(self), err)]
    async fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let mut skills = self.lister.list_skills(user_id, LIST_LIMIT).await?;
        self.describe(&mut skills).await?;
        let extension = self.extension_skills(user_id).await;
        let listed: Vec<SkillSummary> = unshadowed(&extension, &skills)
            .map(extension_summary)
            .collect();
        skills.extend(listed);

        // System skills are visible to everyone; having no update timestamp,
        // they sort after every user skill.
        skills.extend(system_skill_summaries());

        self.leave_out_turned_off(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);

        Ok(skills)
    }

    #[tracing::instrument(skip(self), err)]
    async fn list_routable_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let mut skills = self.lister.list_skills(user_id, ROUTABLE_LIMIT).await?;
        self.leave_out_turned_off(&mut skills).await?;
        self.describe(&mut skills).await?;
        sort_most_recently_updated_first(&mut skills);
        Ok(skills)
    }
}

impl<S, L, R: SkillReader> SkillServiceImpl<S, L, R> {
    /// The skill `user_id` can read under this id, whatever any bot's skill
    /// set says.
    async fn find_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> Result<FoundSkill, SkillError> {
        if let Some(skill) = system_skills::system_skill(document_id) {
            return Ok(FoundSkill::Ready(SkillContent {
                document_id,
                name: skill.name.to_string(),
                content: skill.render_content(),
            }));
        }

        if let Some(skill) = self
            .extension_skills(user_id)
            .await
            .into_iter()
            .find(|skill| skill.id == document_id)
        {
            return Ok(FoundSkill::Ready(SkillContent {
                document_id,
                name: skill.name,
                content: skill.markdown,
            }));
        }

        let receipt = self.reader.authorize(user_id, document_id).await?;
        let document = self.reader.metadata(&receipt).await?;
        if document.deleted
            || document.sub_type != Some(document_sub_type::DocumentSubType::Skill)
            || document.file_type.as_deref() != Some("md")
        {
            return Err(SkillError::NotASkill);
        }
        Ok(FoundSkill::Document(document.name, receipt))
    }

    /// Fill in the descriptions of listed user skills.
    async fn describe(&self, skills: &mut [SkillSummary]) -> Result<(), SkillError> {
        let ids: Vec<uuid::Uuid> = skills.iter().map(|skill| skill.document_id).collect();
        let mut descriptions = self.reader.descriptions(&ids).await?;
        for skill in skills {
            skill.description = descriptions.remove(&skill.document_id);
        }
        Ok(())
    }
}
