//! What a personal bot's profile shows, read from the stores its tabs read.

use std::sync::Arc;

use bot_id::BotId;
use bots_core::{
    action_modes::ports::ActionModesRepo,
    personal_settings::{PersonalBotSettings, PersonalBotSettingsReader, SkillSwitch, every_mode},
    proposals::BotProposalRepo,
};
use rox_user_id::user_id::RoxUserIdStr;
use skills_core::ports::BotSkillSetRepo;
use sqlx::PgPool;

use crate::{action_modes::PgActionModes, pg_bots_repo::PgBotsRepo};

#[cfg(test)]
mod test;

/// [`PersonalBotSettingsReader`] over the stored modes, skill sets and
/// proposals.
pub struct StoredBotSettings {
    modes: PgActionModes,
    skills: Arc<dyn BotSkillSetRepo>,
    proposals: PgBotsRepo,
}

impl StoredBotSettings {
    /// Settings stored in `pool`, with the skill sets the skills domain keeps.
    pub fn new(pool: PgPool, skills: Arc<dyn BotSkillSetRepo>) -> Self {
        Self {
            modes: PgActionModes::new(pool.clone()),
            skills,
            proposals: PgBotsRepo::new(pool),
        }
    }
}

#[async_trait::async_trait]
impl PersonalBotSettingsReader for StoredBotSettings {
    async fn settings(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<PersonalBotSettings, anyhow::Error> {
        let modes =
            self.modes.modes(bot).await.map_err(|error| {
                anyhow::anyhow!("failed to read a bot's action modes: {error:?}")
            })?;
        let skills = self.skills.entries(bot).await?;
        let proposals = self.proposals.pending_proposals(owner, Some(bot)).await?;
        Ok(PersonalBotSettings {
            modes: every_mode(&modes),
            skills: skills
                .into_iter()
                .map(|skill| SkillSwitch {
                    skill_id: skill.skill_id,
                    enabled: skill.enabled,
                })
                .collect(),
            proposals,
        })
    }
}
