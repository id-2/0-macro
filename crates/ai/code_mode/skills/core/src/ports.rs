//! Ports for skill functionality.

use entity_access_core::models::{EntityAccessReceipt, ViewAccessLevel};
use rox_user_id::user_id::RoxUserIdStr;

use futures::future::BoxFuture;

use crate::model::{
    ExtensionSkill, LegacySkillDocument, SkillContent, SkillError, SkillMatchType, SkillSummary,
};

/// Outbound port: the skills registry, which holds system, personal, team,
/// and imported Drive skills, each visible only to whoever may see it.
pub trait SkillCatalog: Send + Sync + 'static {
    /// Up to `limit` enabled skills visible to `user_id`, most recently
    /// updated first, with their descriptions.
    fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<SkillSummary>, SkillError>> + Send;

    /// The instructions of a skill visible to `user_id`, or `None`.
    fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        skill_id: uuid::Uuid,
    ) -> impl Future<Output = Result<Option<SkillContent>, SkillError>> + Send;

    /// `user_id`'s own Drive skill documents not yet imported.
    fn legacy_skill_documents(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Vec<LegacySkillDocument>, SkillError>> + Send;

    /// Import a Drive skill document under its own id; a repeat changes nothing.
    fn import_legacy_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document: LegacySkillDocument,
        markdown: String,
    ) -> impl Future<Output = Result<(), SkillError>> + Send;
}

/// Inbound port: skill use cases exposed to inbound adapters.
pub trait SkillService: Send + Sync + 'static {
    /// Read the complete instructions of a visible skill.
    fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> impl Future<Output = Result<SkillContent, SkillError>> + Send;

    /// Search the skills visible to `user_id` whose name matches `query`,
    /// most recently updated first.
    fn search_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        query: &str,
        match_type: SkillMatchType,
    ) -> impl Future<Output = Result<Vec<SkillSummary>, SkillError>> + Send;

    /// List the skills visible to `user_id`, most recently updated first.
    fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Vec<SkillSummary>, SkillError>> + Send;

    /// The user's skills an agent may load without being asked, as many as
    /// routing considers, most recently updated first, with their descriptions.
    fn list_routable_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> impl Future<Output = Result<Vec<SkillSummary>, SkillError>> + Send;
}

/// Reads a Drive skill document's markdown, only to import it into the registry.
pub trait SkillReader: Send + Sync + 'static {
    /// Obtain proof that the caller can view the document through entity access.
    fn authorize(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: uuid::Uuid,
    ) -> impl Future<Output = Result<EntityAccessReceipt<ViewAccessLevel>, SkillError>> + Send;

    /// Read the complete current markdown of an authorized document.
    fn markdown(
        &self,
        receipt: EntityAccessReceipt<ViewAccessLevel>,
    ) -> impl Future<Output = Result<String, SkillError>> + Send;
}

/// Outbound port: the skills the enabled extension packages of the user's
/// profile give the agent. A disabled or removed package gives none.
pub trait ExtensionSkillSource: Send + Sync + 'static {
    /// The extension skills of `user_id`'s effective profile.
    fn extension_skills<'a>(
        &'a self,
        user_id: &'a RoxUserIdStr<'a>,
    ) -> BoxFuture<'a, Result<Vec<ExtensionSkill>, SkillError>>;
}
