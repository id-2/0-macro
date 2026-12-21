//! Reads Drive skill documents, only to import them into the skills registry.

use std::sync::Arc;

use lexical_client::LexicalClient;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;
use {
    entity_access_core::models::EntityAccessReceipt, entity_access_core::models::EntityType,
    entity_access_core::models::ViewAccessLevel, entity_access_core::ports::EntityAccessService,
};

use skills_core::{model::SkillError, ports::SkillReader};

/// Reads a Drive skill document's markdown once the caller may view it.
pub struct DocumentSkillReader<A> {
    access: Arc<A>,
    lexical: Arc<LexicalClient>,
}

impl<A> Clone for DocumentSkillReader<A> {
    fn clone(&self) -> Self {
        Self {
            access: self.access.clone(),
            lexical: self.lexical.clone(),
        }
    }
}

impl<A> DocumentSkillReader<A> {
    /// Build the adapter from the services shared by document tools.
    pub fn new(access: Arc<A>, lexical: Arc<LexicalClient>) -> Self {
        Self { access, lexical }
    }
}

impl<A: EntityAccessService> SkillReader for DocumentSkillReader<A> {
    async fn authorize(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document_id: Uuid,
    ) -> Result<EntityAccessReceipt<ViewAccessLevel>, SkillError> {
        self.access
            .generate_entity_access_receipt(
                user_id,
                None,
                &document_id.to_string(),
                EntityType::Document,
            )
            .await
            .map_err(SkillError::AccessDenied)
    }

    async fn markdown(
        &self,
        receipt: EntityAccessReceipt<ViewAccessLevel>,
    ) -> Result<String, SkillError> {
        self.lexical
            .get_agent_markdown(&receipt.entity().entity_id)
            .await
            .map_err(SkillError::ReadFailed)
    }
}
