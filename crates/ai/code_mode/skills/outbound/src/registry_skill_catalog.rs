//! The skills registry as the agent tools' skill catalog.

use std::sync::Arc;

use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use skills_core::{
    model::{LegacySkillDocument, SkillContent, SkillError, SkillSummary},
    ports::SkillCatalog,
};
use skills_registry_core::{
    models::{self as registry, SkillRegistryError},
    ports::SkillsRegistryService,
};

/// Lists, reads, and imports skills through the skills registry service.
pub struct RegistrySkillCatalog<S> {
    registry: Arc<S>,
}

impl<S> Clone for RegistrySkillCatalog<S> {
    fn clone(&self) -> Self {
        Self {
            registry: self.registry.clone(),
        }
    }
}

impl<S> RegistrySkillCatalog<S> {
    /// Build the catalog over the registry service.
    pub fn new(registry: Arc<S>) -> Self {
        Self { registry }
    }
}

impl<S: SkillsRegistryService> SkillCatalog for RegistrySkillCatalog<S> {
    async fn list_skills(
        &self,
        user_id: &RoxUserIdStr<'_>,
        limit: u16,
    ) -> Result<Vec<SkillSummary>, SkillError> {
        let skills = self
            .registry
            .list_routable_skills(&user_id.to_string(), limit)
            .await
            .map_err(|error| SkillError::ListFailed(error.into()))?;
        Ok(skills
            .into_iter()
            .map(|skill| SkillSummary {
                document_id: skill.id,
                name: skill.title,
                description: (!skill.description.is_empty()).then_some(skill.description),
                updated_at: Some(skill.updated_at),
            })
            .collect())
    }

    async fn read_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        skill_id: Uuid,
    ) -> Result<Option<SkillContent>, SkillError> {
        match self
            .registry
            .read_runtime_skill(&user_id.to_string(), skill_id)
            .await
        {
            Ok(skill) => Ok(Some(SkillContent {
                document_id: skill.skill_id,
                name: skill.title,
                content: skill.markdown_body,
            })),
            Err(SkillRegistryError::NotFound) => Ok(None),
            Err(error) => Err(SkillError::ReadFailed(error.into())),
        }
    }

    async fn legacy_skill_documents(
        &self,
        user_id: &RoxUserIdStr<'_>,
    ) -> Result<Vec<LegacySkillDocument>, SkillError> {
        let documents = self
            .registry
            .list_unimported_legacy_skills(&user_id.to_string())
            .await
            .map_err(|error| SkillError::ListFailed(error.into()))?;
        Ok(documents
            .into_iter()
            .map(|document| LegacySkillDocument {
                document_id: document.document_id,
                name: document.title,
                description: document.description,
            })
            .collect())
    }

    async fn import_legacy_skill(
        &self,
        user_id: &RoxUserIdStr<'_>,
        document: LegacySkillDocument,
        markdown: String,
    ) -> Result<(), SkillError> {
        self.registry
            .import_legacy_skill(
                &user_id.to_string(),
                registry::LegacySkillDocument {
                    document_id: document.document_id,
                    title: document.name,
                    description: document.description,
                },
                markdown,
            )
            .await
            .map_err(|error| SkillError::ReadFailed(error.into()))
    }
}
