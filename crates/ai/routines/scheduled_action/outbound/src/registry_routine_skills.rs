//! The skills a routine's owner bound to it, read from the skills registry.

use std::sync::Arc;

use anyhow::Result;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use scheduled_action_core::ports::RoutineSkills;
use skills_registry_core::{
    models::{SkillBindingTargetKind, render_bound_skills},
    ports::SkillsRegistryService,
};

/// Resolves a routine's bindings through the skills registry, which checks
/// each pinned revision against its digest and leaves out one that fails.
pub struct RegistryRoutineSkills<S> {
    registry: Arc<S>,
}

impl<S> RegistryRoutineSkills<S> {
    /// Read bindings through `registry`.
    pub fn new(registry: Arc<S>) -> Self {
        Self { registry }
    }
}

#[async_trait::async_trait]
impl<S: SkillsRegistryService> RoutineSkills for RegistryRoutineSkills<S> {
    async fn bound_instructions(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        routine: Uuid,
    ) -> Result<Option<String>> {
        let bound = self
            .registry
            .for_bot(bot)
            .resolve_bound_skills(
                &owner.to_string(),
                SkillBindingTargetKind::Routine,
                &routine.to_string(),
            )
            .await?;
        Ok(render_bound_skills(&bound))
    }
}
