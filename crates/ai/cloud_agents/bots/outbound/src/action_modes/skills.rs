//! The skills turned off for bots, as the skills domain keeps them.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use bot_id::BotId;
use bots_core::action_modes::ports::TurnedOffSkills;
use rootcause::Report;
use skills_core::ports::BotSkillSetRepo;
use uuid::Uuid;

/// [`TurnedOffSkills`] over the bots' skill sets.
pub struct BotSkillSets(pub Arc<dyn BotSkillSetRepo>);

#[async_trait]
impl TurnedOffSkills for BotSkillSets {
    async fn turned_off(&self, bot: BotId) -> Result<HashSet<Uuid>, Report> {
        self.0
            .turned_off(bot)
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }
}
