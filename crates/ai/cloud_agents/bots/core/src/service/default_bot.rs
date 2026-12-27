//! Recording and announcing a user's default bot.

use super::*;
use crate::{default_bot::default_bot_request, models::DefaultBotClaim, ports::DefaultBotRecords};
use ai_toolset::action_policy::Wording;

impl<R: BotRepo, B: RoxEventBroker, T: HarnessTeamAgents, C: McpAppCatalog> DefaultBotRecords
    for BotServiceImpl<R, B, T, C>
{
    async fn claim_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotClaim, BotError> {
        let claim = self
            .repo
            .claim_default_bot(user_id.clone(), default_bot_request)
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

    async fn name_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
        language: &str,
    ) -> Result<(), BotError> {
        let name = default_bot_request(Wording::of(Some(language))).name;
        let renamed = self
            .repo
            .rename_untouched_default_bot(&user_id, &name)
            .await
            .map_err(|err| BotError::Repo(err.into()))?;
        if let Some((bot_id, updated_at)) = renamed {
            self.publish_bot_event(&BotMacroEvent::updated(BotUpdatedMetadata {
                bot_id,
                owner: BotOwner::User {
                    user_id: user_id.as_ref().to_owned(),
                },
                actor_user_id: user_id,
                name: Some(name),
                handle: None,
                description: None,
                avatar_url: None,
                updated_at,
            }));
        }
        Ok(())
    }
}
