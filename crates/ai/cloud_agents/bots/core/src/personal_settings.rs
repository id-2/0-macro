//! What a personal bot's profile shows its owner beside the agent itself.

use ai_toolset::action_policy::ActionType;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use strum::IntoEnumIterator;
use uuid::Uuid;

use crate::{
    action_modes::{models::ActionModeSetting, ports::mode_or_default},
    proposals::BotProposal,
};

/// A skill turned on or off for a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSwitch {
    /// The skill.
    pub skill_id: Uuid,
    /// Whether the bot may use it.
    pub enabled: bool,
}

/// The parts of a personal bot kept outside its agent record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonalBotSettings {
    /// The mode of every type of action.
    pub modes: Vec<ActionModeSetting>,
    /// Skills turned on or off for it. One that is not here is on.
    pub skills: Vec<SkillSwitch>,
    /// The changes to it that wait for its owner, newest first.
    pub proposals: Vec<BotProposal>,
}

/// Reads them. The caller has checked that `owner` owns `bot`. Object-safe:
/// hosts hold it erased.
#[async_trait::async_trait]
pub trait PersonalBotSettingsReader: Send + Sync + 'static {
    /// The settings of `bot` as its owner's app shows them now.
    async fn settings(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
    ) -> Result<PersonalBotSettings, anyhow::Error>;
}

/// The mode of every type of action, given those the owner chose.
#[must_use]
pub fn every_mode(chosen: &[ActionModeSetting]) -> Vec<ActionModeSetting> {
    ActionType::iter()
        .map(|action_type| {
            let mode = chosen
                .iter()
                .find(|setting| setting.action_type == action_type)
                .map(|setting| setting.mode);
            ActionModeSetting {
                action_type,
                mode: mode_or_default(mode, action_type),
            }
        })
        .collect()
}
