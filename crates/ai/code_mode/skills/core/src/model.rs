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
