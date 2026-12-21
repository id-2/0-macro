//! Holding a program's changes to a personal bot for its owner, and making the
//! ones the owner approved.

use super::*;
use crate::{
    models::runs_on_built_in_runtime,
    proposals::{
        BotCaller, BotChangeGate, BotEdit, BotProposal, BotProposalRepo, NewPersonalBot,
        NewProposal, PROPOSAL_LIFETIME, PersonalBotChanges, ProposedChange, RequestedChange,
        bot_version,
    },
};

const DELETE_REFUSAL: &str = "Only the owner of a personal bot can delete it. Tell them to delete it in the bot's settings; you can pause it instead.";
const OWNERSHIP_REFUSAL: &str = "Only the owner of a personal bot can give it to a team. Tell them to do it in the bot's settings.";
const BECOME_PERSONAL_REFUSAL: &str = "Only its owner can turn an existing agent into a personal bot. Tell them to do it in the agent's settings.";

/// A held change, before it is stored.
struct Held {
    bot_id: Option<BotId>,
    change: ProposedChange,
    previous: Option<BotEdit>,
    subject: Option<String>,
    version: Option<String>,
}

impl Held {
    fn edit(agent: &Agent, edit: BotEdit) -> Self {
        Self {
            bot_id: Some(agent.bot.id),
            previous: Some(BotEdit::current(agent).limited_to(&edit)),
            change: ProposedChange::EditBot(edit),
            subject: None,
            version: Some(bot_version(agent)),
        }
    }
}

impl<R, B, T, C> BotServiceImpl<R, B, T, C>
where
    R: BotRepo,
    B: RoxEventBroker,
    T: HarnessTeamAgents,
    C: McpAppCatalog,
{
    /// A bot the user may manage and its agent, none for a bot without one.
    async fn manageable_with_agent(
        &self,
        user: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<(Bot, Option<Agent>), BotError> {
        let bot = self.ensure_manageable(user.clone(), bot_id).await?;
        let agent = self
            .repo
            .get_agent(bot_id)
            .await
            .map_err(|err| BotError::Repo(err.into()))?;
        Ok((bot, agent))
    }

    /// The replacement an edit amounts to, checked as the owner's own would be.
    async fn checked_edit(
        &self,
        agent: &Agent,
        edit: BotEdit,
    ) -> Result<UpdateAgentRequest, BotError> {
        let mut request = edit.apply_to(agent);
        personal::settle_update(agent, &mut request)?;
        validate_update_agent_request(&request)?;
        reject_unknown_mcp_apps(&self.mcp_apps, &request.mcp, agent.mcp.servers()).await?;
        Ok(request)
    }

    async fn hold_edit(&self, agent: &Agent, edit: BotEdit) -> Result<Option<Held>, BotError> {
        if edit.is_empty() {
            return Ok(None);
        }
        let settled = self.checked_edit(agent, edit.clone()).await?;
        // The card shows the handle as it will be stored.
        let edit = BotEdit {
            handle: edit.handle.map(|_| settled.handle),
            ..edit
        };
        Ok(Some(Held::edit(agent, edit)))
    }

    async fn hold_new_bot(&self, bot: NewPersonalBot) -> Result<Option<Held>, BotError> {
        let mut request = CreateAgentRequest::from(bot);
        personal::settle_create(&mut request)?;
        validate_agent_request(&request)?;
        reject_unknown_mcp_apps(&self.mcp_apps, &request.mcp, &[]).await?;
        Ok(Some(Held {
            bot_id: None,
            change: ProposedChange::CreateBot(NewPersonalBot::from(&request)),
            previous: None,
            subject: None,
            version: None,
        }))
    }

    async fn held(
        &self,
        user: &RoxUserIdStr<'static>,
        change: RequestedChange<'_>,
    ) -> Result<Option<Held>, BotError> {
        match change {
            RequestedChange::Configure(bot_id, patch) => {
                let (bot, agent) = self.manageable_with_agent(user, bot_id).await?;
                let Some(agent) = agent else {
                    return Ok(None);
                };
                if agent.personal {
                    personal::refuse_runtime_choice(&agent, patch)?;
                    return self.hold_edit(&agent, patch.into()).await;
                }
                let becomes_personal = matches!(bot.owner, Some(BotOwner::User { .. }))
                    && patch
                        .harness
                        .as_ref()
                        .is_some_and(|selection| runs_on_built_in_runtime(&selection.harness));
                if becomes_personal {
                    return Err(BotError::OwnerOnly(BECOME_PERSONAL_REFUSAL));
                }
                Ok(None)
            }
            RequestedChange::Replace(bot_id, request) => {
                let (_, agent) = self.manageable_with_agent(user, bot_id).await?;
                let Some(agent) = agent else {
                    return Ok(None);
                };
                if agent.personal {
                    if request.team_id.is_some() {
                        return Err(BotError::OwnerOnly(OWNERSHIP_REFUSAL));
                    }
                    let edit =
                        BotEdit::requested(request).differing_from(&BotEdit::current(&agent));
                    return self.hold_edit(&agent, edit).await;
                }
                if request.team_id.is_none() && runs_on_built_in_runtime(&request.harness) {
                    return Err(BotError::OwnerOnly(BECOME_PERSONAL_REFUSAL));
                }
                Ok(None)
            }
            RequestedChange::Profile(bot_id, patch) => {
                let (bot, agent) = self.manageable_with_agent(user, bot_id).await?;
                if let Some(agent) = agent.filter(|agent| agent.personal) {
                    if patch.has_agent == Some(false) {
                        return Err(BotError::BadRequest(
                            "a personal bot always runs as an agent; pause it to stop it"
                                .to_owned(),
                        ));
                    }
                    return self.hold_edit(&agent, patch.into()).await;
                }
                // Otherwise a program could make itself an agent out of a
                // webhook bot, past the owner and their limit.
                if matches!(bot.owner, Some(BotOwner::User { .. }))
                    && !bot.has_agent
                    && patch.has_agent == Some(true)
                {
                    return Err(BotError::OwnerOnly(BECOME_PERSONAL_REFUSAL));
                }
                Ok(None)
            }
            RequestedChange::CreateAgent(request) => {
                if request.team_id.is_some() || !runs_on_built_in_runtime(&request.harness) {
                    return Ok(None);
                }
                self.hold_new_bot(request.into()).await
            }
            RequestedChange::CreateBot(request) => {
                if request.team_id.is_some() || request.has_agent != Some(true) {
                    return Ok(None);
                }
                self.hold_new_bot(request.into()).await
            }
            RequestedChange::JoinChannel(bot_id, channel_id) => {
                let (_, agent) = self.manageable_with_agent(user, bot_id).await?;
                let Some(agent) = agent.filter(|agent| agent.personal) else {
                    return Ok(None);
                };
                if agent.channel_scope == AgentChannelScope::All {
                    return Err(BotError::BadRequest(
                        "this bot already answers in every channel its owner can use".to_owned(),
                    ));
                }
                self.require_channel(user, channel_id).await?;
                let names = self
                    .repo
                    .channel_names(&[channel_id])
                    .await
                    .map_err(|err| BotError::Repo(err.into()))?;
                Ok(Some(Held {
                    bot_id: Some(bot_id),
                    change: ProposedChange::JoinChannel { channel_id },
                    previous: None,
                    subject: names.into_iter().next().and_then(|(_, name)| name),
                    version: None,
                }))
            }
            RequestedChange::Delete(bot_id) => {
                let (_, agent) = self.manageable_with_agent(user, bot_id).await?;
                if agent.is_some_and(|agent| agent.personal) {
                    return Err(BotError::OwnerOnly(DELETE_REFUSAL));
                }
                Ok(None)
            }
        }
    }

    async fn require_channel(
        &self,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
    ) -> Result<(), BotError> {
        if self
            .repo
            .user_has_channels(user.clone(), &[channel_id])
            .await
            .map_err(|err| BotError::Repo(err.into()))?
        {
            Ok(())
        } else {
            Err(BotError::Unauthorized)
        }
    }
}

impl<R, B, T, C> BotChangeGate for BotServiceImpl<R, B, T, C>
where
    R: BotRepo + BotProposalRepo,
    B: RoxEventBroker,
    T: HarnessTeamAgents,
    C: McpAppCatalog,
{
    async fn hold_for_owner(
        &self,
        user: RoxUserIdStr<'static>,
        caller: BotCaller,
        change: RequestedChange<'_>,
    ) -> Result<Option<BotProposal>, BotError> {
        let BotCaller::Program {
            bot_id: proposed_by,
        } = caller
        else {
            return Ok(None);
        };
        let Some(held) = self.held(&user, change).await? else {
            return Ok(None);
        };
        let proposal = self
            .repo
            .save_proposal(NewProposal {
                user_id: user,
                bot_id: held.bot_id,
                proposed_by,
                change: held.change,
                previous: held.previous,
                subject: held.subject,
                object_version: held.version,
                expires_at: Utc::now() + PROPOSAL_LIFETIME,
            })
            .await?;
        tracing::info!(proposal = %proposal.id, "held a program's change to a personal bot");
        Ok(Some(proposal))
    }
}

impl<R, B, T, C> PersonalBotChanges for BotServiceImpl<R, B, T, C>
where
    R: BotRepo,
    B: RoxEventBroker,
    T: HarnessTeamAgents,
    C: McpAppCatalog,
{
    async fn personal_bot(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<Agent, BotError> {
        let (_, agent) = self.manageable_with_agent(&user, bot_id).await?;
        agent
            .filter(|agent| agent.personal)
            .ok_or_else(|| BotError::BadRequest("this is not a personal bot".to_owned()))
    }

    async fn edit_personal_bot(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
        edit: BotEdit,
        version: Option<&str>,
    ) -> Result<Agent, BotError> {
        let agent = self.personal_bot(user.clone(), bot_id).await?;
        if version != Some(bot_version(&agent).as_str()) {
            return Err(BotError::ChangedSince);
        }
        let request = self.checked_edit(&agent, edit).await?;
        self.replace_agent(user, &agent.bot, request, Some(agent.bot.updated_at))
            .await
    }

    async fn join_channel(
        &self,
        user: RoxUserIdStr<'static>,
        bot_id: BotId,
        channel_id: Uuid,
    ) -> Result<(), BotError> {
        self.personal_bot(user.clone(), bot_id).await?;
        self.require_channel(&user, channel_id).await?;
        self.repo
            .add_bot_to_channel(channel_id, bot_id)
            .await
            .map_err(|err| BotError::Repo(err.into()))?;
        self.announce_bot_membership(&user, vec![channel_id]).await;
        Ok(())
    }
}
