//! Checking new agents, and creating a personal bot under an id its caller
//! chose.

use super::*;
use crate::{
    ports::{KeyedCreation, KeyedPersonalBots},
    proposals::NewPersonalBot,
};

impl<R: BotRepo, B, T, C: McpAppCatalog> BotServiceImpl<R, B, T, C> {
    /// `req` with what Rox decides filled in, or why nobody may create it.
    pub(super) async fn checked_create_request(
        &self,
        caller: &RoxUserIdStr<'static>,
        mut req: CreateAgentRequest,
    ) -> Result<CreateAgentRequest, BotError> {
        personal::settle_create(&mut req)?;
        validate_agent_request(&req)?;
        reject_unknown_mcp_apps(&self.mcp_apps, &req.mcp, &[]).await?;
        if req.channel_scope == AgentChannelScope::Selected
            && !self
                .repo
                .user_has_channels(caller.clone(), &req.channel_ids)
                .await
                .map_err(|err| BotError::Repo(err.into()))?
        {
            return Err(BotError::Unauthorized);
        }
        Ok(req)
    }
}

impl<R, B, T, C> KeyedPersonalBots for BotServiceImpl<R, B, T, C>
where
    R: BotRepo,
    B: RoxEventBroker,
    T: HarnessTeamAgents,
    C: McpAppCatalog,
{
    async fn create_personal_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
        bot: NewPersonalBot,
    ) -> Result<Agent, BotError> {
        let req = self.checked_create_request(&user_id, bot.into()).await?;
        let creation = self
            .repo
            .create_personal_bot(user_id.clone(), bot_id, req)
            .await
            .map_err(binding_error)?;

        let agent = match creation {
            KeyedCreation::Created(agent) => agent,
            KeyedCreation::Existing(agent) => return Ok(agent),
            KeyedCreation::IdTaken => {
                return Err(BotError::NotFound(
                    "the bot made under this id is gone".to_owned(),
                ));
            }
        };
        self.publish_agent_created(&agent, user_id.clone());
        self.announce_bot_membership(&user_id, agent.channel_ids.clone())
            .await;
        Ok(agent)
    }
}
