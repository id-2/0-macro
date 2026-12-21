//! Persona eligibility for private user-agent conversations.

use super::*;
use crate::ports::AgentDmEligibility;
use channels_core::{agent_dm::AgentDmAuthorizer, ports::ChannelMutationErr};

impl<R: BotRepo, B: RoxEventBroker, T: HarnessTeamAgents, C: McpAppCatalog> AgentDmEligibility
    for BotServiceImpl<R, B, T, C>
{
    async fn authorize_agent_dm(
        &self,
        caller: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), BotError> {
        if let Some(bot) = bot_id::system_bot(bot_id) {
            return if bot.has_agent {
                Ok(())
            } else {
                Err(BotError::Unauthorized)
            };
        }
        let bot = self.ensure_manageable(caller, bot_id).await?;
        if !bot.has_agent
            || self
                .repo
                .get_agent(bot_id)
                .await
                .map_err(|error| BotError::Repo(error.into()))?
                .is_none()
        {
            return Err(BotError::Unauthorized);
        }
        Ok(())
    }
}

/// Adapts the bot service's authorized persona catalog to channel DM creation.
pub struct BotServiceDmAuthorizer<B>(pub B);

impl<B: AgentDmEligibility> AgentDmAuthorizer for BotServiceDmAuthorizer<B> {
    async fn authorize(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(), ChannelMutationErr> {
        self.0
            .authorize_agent_dm(user_id, bot_id)
            .await
            .map_err(|error| match error {
                BotError::Unauthorized | BotError::NotFound(_) => {
                    ChannelMutationErr::Forbidden("This agent is unavailable to you".to_owned())
                }
                BotError::BadRequest(message) => ChannelMutationErr::BadRequest(message),
                error @ (BotError::AgentTeammateComputer
                | BotError::PersonalBotRefused(_)
                | BotError::OwnerOnly(_)
                | BotError::ChangedSince
                | BotError::Proposal(_)) => ChannelMutationErr::BadRequest(error.to_string()),
                BotError::Unavailable(message) => {
                    ChannelMutationErr::Repo(anyhow::anyhow!(message))
                }
                BotError::Repo(error) => ChannelMutationErr::Repo(error),
            })
    }
}
