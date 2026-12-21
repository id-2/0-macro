//! Recording and announcing a user's default bot.

use super::*;
use crate::{default_bot::default_bot_request, models::DefaultBotClaim, ports::DefaultBotRecords};

impl<R: BotRepo, B: RoxEventBroker, T: HarnessTeamAgents, C: McpAppCatalog> DefaultBotRecords
    for BotServiceImpl<R, B, T, C>
{
    async fn claim_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotClaim, BotError> {
        let claim = self
            .repo
            .claim_default_bot(user_id.clone(), default_bot_request())
            .await
            .map_err(|err| BotError::Repo(err.into()))?;
        if let Some(created) = &claim.created {
            self.publish_agent_created(created, user_id);
        }
        Ok(claim)
    }

    async fn complete_default_bot(&self, user_id: RoxUserIdStr<'static>) -> Result<(), BotError> {
        self.repo
            .complete_default_bot(user_id)
            .await
            .map_err(|err| BotError::Repo(err.into()))
    }
}
