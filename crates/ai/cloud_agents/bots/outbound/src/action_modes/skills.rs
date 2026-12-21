//! Skills as the skills domain keeps them, for bots' action modes.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use bot_id::BotId;
use bots_core::action_modes::ports::Skills;
use rootcause::Report;
use skills_core::ports::BotSkillSetRepo;
use uuid::Uuid;

/// [`Skills`] over the bots' skill sets.
pub struct BotSkillSets(pub Arc<dyn BotSkillSetRepo>);

#[async_trait]
impl Skills for BotSkillSets {
    async fn turned_off(&self, bot: BotId) -> Result<HashSet<Uuid>, Report> {
        self.0
            .turned_off(bot)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }

    async fn any_skill(&self, ids: &[Uuid]) -> Result<bool, Report> {
        self.0
            .any_skill(ids)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }
}
