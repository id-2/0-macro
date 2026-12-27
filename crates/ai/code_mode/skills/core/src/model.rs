//! Domain models for skills.

use chrono::{DateTime, Utc};

/// A skill returned from a skill search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillSummary {
    /// The skill id; an imported Drive skill keeps its document id.
    pub document_id: uuid::Uuid,
    /// The name of the skill.
    pub name: String,
    /// When to use the skill.
    pub description: Option<String>,
    /// When the skill document was last updated, when known.
    pub updated_at: Option<DateTime<Utc>>,
}

/// How search terms are matched against skill names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkillMatchType {
    /// Prefix matching: a single-word term matches tokens that start with it.
    #[default]
    Partial,
    /// Whole-token / exact-phrase matching, no prefix expansion.
    Exact,
}

/// Errors returned by skill operations.
#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    /// The request is invalid.
    #[error("{0}")]
    InvalidRequest(String),
    /// The skill could not be read.
    #[error("skill reading failed")]
    ReadFailed(#[source] anyhow::Error),
    /// The caller cannot view the skill document.
    #[error("skill not found or access denied")]
    AccessDenied(#[source] entity_access_core::models::AccessError),
    /// The requested document is not an active markdown skill.
    #[error("document is not an active skill; use ListSkills to find skills")]
    NotASkill,
    /// The search backend failed.
    #[error("skill search failed")]
    SearchFailed(#[source] anyhow::Error),
    /// The listing backend failed.
    #[error("skill listing failed")]
    ListFailed(#[source] anyhow::Error),
    /// The bot the caller acts as has this skill turned off.
    #[error("this skill is turned off for this agent; its owner can turn it on")]
    TurnedOff,
    /// Which skills the acting bot has turned off could not be read, so none
    /// are offered.
    #[error("the agent's skill set is unavailable")]
    SkillSetUnavailable(#[source] anyhow::Error),
}

/// One skill turned on or off for one bot. A skill with no entry works for the
/// bot as it does for its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSkill {
    /// The skill's id in the registry, the same across its revisions, or the
    /// extension skill's id.
    pub skill_id: uuid::Uuid,
    /// Whether the bot may use the skill.
    pub enabled: bool,
    /// When the entry last changed.
    pub updated_at: DateTime<Utc>,
}

/// Who asks to change a bot's skill set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillSetCaller {
    /// The bot's owner in person.
    Owner,
    /// A program with the owner's access, such as the bot itself. It may only
    /// turn skills off.
    Program,
}

/// Errors returned when reading or changing a bot's skill set.
#[derive(Debug, thiserror::Error)]
pub enum SkillSetError {
    /// The caller owns no bot with this id.
    #[error("agent not found")]
    BotNotFound,
    /// A program asked to turn a skill on, which only the owner may do.
    #[error("only the agent's owner can turn a skill on")]
    EnableNeedsOwner {
        /// The bot the skill would be turned on for.
        bot_id: bot_id::BotId,
        /// The skill to turn on.
        skill_id: uuid::Uuid,
    },
    /// The owner has no such skill, or it could not be checked.
    #[error(transparent)]
    Skill(#[from] SkillError),
    /// The skill set could not be read or written.
    #[error("the agent's skill set is unavailable")]
    Storage(#[source] anyhow::Error),
}

/// A skill's complete instructions, independent of the agent harness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillContent {
    /// The skill id; an imported Drive skill keeps its document id.
    pub document_id: uuid::Uuid,
    /// The skill's display name.
    pub name: String,
    /// The full markdown instructions to follow for the invoking request.
    pub content: String,
}

/// A user's own Drive skill document, waiting to be imported into the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacySkillDocument {
    /// The document id, which the imported skill keeps.
    pub document_id: uuid::Uuid,
    /// The document name.
    pub name: String,
    /// The document's skill description, empty when it has none.
    pub description: String,
}

/// A skill an enabled extension package gives the agent: static markdown from
/// its signed release, never text its code computes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionSkill {
    /// Derived by the extension platform from the package and contribution ids.
    pub id: uuid::Uuid,
    /// The skill name from the manifest.
    pub name: String,
    /// The package that gives it, shown beside the name.
    pub package_id: String,
    /// When to use the skill.
    pub description: String,
    /// The complete instructions.
    pub markdown: String,
}
