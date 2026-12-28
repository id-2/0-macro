//! Bots made from catalog templates, through the services that own bots,
//! their chats, skills, routines and connections.

use std::{collections::BTreeSet, sync::Arc};

use bot_id::BotId;
use bots_core::{
    default_bot::BotChats,
    models::{
        Agent, AgentChannelScope, AgentChannelSelection, AgentMcpServers, BotOwner,
        MAX_PERSONAL_BOTS, PatchAgentRequest,
    },
    ports::{BotError, BotService, KeyedPersonalBots, PersonalBotRefusal},
    proposals::NewPersonalBot,
};
use extensions::domain::{
    bot_template::{
        BotChanges, BotContents, BotTemplateInstaller, CreateBotError, CreatedBot, NewBot,
    },
    models::{PortError, UserId},
};
use integrations_core::service::ConnectionManagementService;
use rox_user_id::user_id::RoxUserIdStr;
use skills_core::ports::BotSkillSetRepo;
use uuid::Uuid;

use super::{bot_automations::BotAutomations, bot_routines::connected_apps};

#[cfg(test)]
mod test;

/// Installs bot templates over the services that own what a bot has.
pub struct BotServicesInstaller<Bots, Connections> {
    bots: Bots,
    skills: Arc<dyn BotSkillSetRepo>,
    /// `None` where no connection can exist, so every needed one is missing.
    connections: Option<Connections>,
    automations: Arc<dyn BotAutomations>,
    chats: Arc<dyn BotChats>,
}

impl<Bots, Connections> BotServicesInstaller<Bots, Connections> {
    /// Compose the services at the service root.
    pub fn new(
        bots: Bots,
        skills: Arc<dyn BotSkillSetRepo>,
        connections: Option<Connections>,
        automations: Arc<dyn BotAutomations>,
        chats: Arc<dyn BotChats>,
    ) -> Self {
        Self {
            bots,
            skills,
            connections,
            automations,
            chats,
        }
    }
}

/// A service error whose text stays in the logs of the service that raised it.
#[derive(Debug, thiserror::Error)]
#[error("{0} failed")]
struct ServiceFailed(&'static str);

fn failed(service: &'static str) -> impl Fn(&dyn std::fmt::Debug) -> PortError {
    move |error| {
        tracing::warn!(?error, service, "bot template step failed");
        PortError::new(ServiceFailed(service))
    }
}

fn person(owner: &UserId) -> Result<RoxUserIdStr<'static>, PortError> {
    RoxUserIdStr::try_from(owner.as_str().to_owned())
        .map_err(|_| PortError::new(ServiceFailed("reading the user id")))
}

fn belongs_to(agent: &Agent, owner: &RoxUserIdStr<'_>) -> bool {
    let owned = matches!(
        &agent.bot.owner,
        Some(BotOwner::User { user_id }) if user_id == owner.as_ref()
    );
    agent.personal && owned
}

impl<Bots: BotService, Connections: ConnectionManagementService>
    BotServicesInstaller<Bots, Connections>
{
    /// Give a created bot its skills and automations.
    async fn equip(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        bot: &NewBot,
    ) -> Result<(), PortError> {
        for skill in &bot.skills {
            self.skills
                .set(bot_id, *skill, true)
                .await
                .map_err(|error| failed("turning a skill on")(&error))?;
        }
        self.automations
            .write(owner, bot_id, &bot.automations)
            .await
    }

    /// Delete the bot. What it kept elsewhere is removed by the deletion the
    /// bot service begins; its skills go at once, for a repeat of the install.
    async fn delete(&self, owner: &RoxUserIdStr<'static>, bot_id: BotId) -> Result<(), PortError> {
        match self.bots.delete_bot(owner.clone(), bot_id).await {
            Ok(()) | Err(BotError::NotFound(_)) => {}
            Err(error) => return Err(failed("deleting a bot")(&error)),
        }
        self.skills
            .delete_all_for_bot(bot_id)
            .await
            .map_err(|error| failed("deleting a skill set")(&error))?;
        Ok(())
    }

    async fn skills_on(&self, bot_id: BotId) -> Result<BTreeSet<Uuid>, PortError> {
        let entries = self
            .skills
            .entries(bot_id)
            .await
            .map_err(|error| failed("reading a skill set")(&error))?;
        Ok(entries
            .into_iter()
            .filter(|skill| skill.enabled)
            .map(|skill| skill.skill_id)
            .collect())
    }
}

#[async_trait::async_trait]
impl<Bots, Connections> BotTemplateInstaller for BotServicesInstaller<Bots, Connections>
where
    Bots: BotService + KeyedPersonalBots,
    Connections: ConnectionManagementService,
{
    async fn has_room(&self, owner: &UserId) -> Result<bool, PortError> {
        let owner = person(owner)?;
        let agents = self
            .bots
            .list_agents(owner.clone())
            .await
            .map_err(|error| failed("listing bots")(&error))?;
        let personal = agents
            .iter()
            .filter(|agent| belongs_to(agent, &owner))
            .count();
        Ok(personal < MAX_PERSONAL_BOTS)
    }

    async fn connected(
        &self,
        owner: &UserId,
        apps: &BTreeSet<String>,
    ) -> Result<BTreeSet<String>, PortError> {
        let Some(connections) = &self.connections else {
            return Ok(BTreeSet::new());
        };
        if apps.is_empty() {
            return Ok(BTreeSet::new());
        }
        let connected = connected_apps(connections, &person(owner)?)
            .await
            .map_err(|error| failed("listing connections")(&error))?;
        Ok(connected.intersection(apps).cloned().collect())
    }

    async fn create(&self, owner: &UserId, bot: &NewBot) -> Result<CreatedBot, CreateBotError> {
        // A built-in agent's handle is as taken as another bot's.
        if bot_id::system_bot_by_handle(&bot.handle).is_some() {
            return Err(CreateBotError::HandleTaken);
        }
        let owner = person(owner)?;
        let bot_id = BotId::new_from_uuid(bot.id);
        let new_bot = NewPersonalBot {
            name: bot.name.clone(),
            handle: bot.handle.clone(),
            description: Some(bot.description.clone()),
            avatar_url: Some(bot.avatar.clone()),
            instructions: bot.instructions.clone(),
            channels: AgentChannelSelection {
                channel_scope: AgentChannelScope::All,
                channel_ids: Vec::new(),
            },
            mcp: AgentMcpServers::OwnerConnections,
            auto_accept_permissions: None,
            is_coding: false,
        };
        match self
            .bots
            .create_personal_bot(owner.clone(), bot_id, new_bot)
            .await
        {
            Ok(_) => {}
            Err(BotError::PersonalBotRefused(PersonalBotRefusal::LimitReached)) => {
                return Err(CreateBotError::LimitReached);
            }
            Err(BotError::PersonalBotRefused(PersonalBotRefusal::HandleTaken)) => {
                return Err(CreateBotError::HandleTaken);
            }
            Err(error) => return Err(failed("creating a bot")(&error).into()),
        }

        if let Err(error) = self.equip(&owner, bot_id, bot).await {
            // A bot without its skills or automations is not what was confirmed.
            self.delete(&owner, bot_id).await?;
            return Err(error.into());
        }
        // The bot is whole without its chat, which opening the bot creates.
        if let Err(error) = self.chats.open_pinned_chat(&owner, bot_id).await {
            tracing::error!(?error, %bot_id, "failed to open a template bot's chat");
        }
        Ok(CreatedBot { bot_id: bot.id })
    }

    async fn discard(&self, owner: &UserId, bot_id: Uuid) -> Result<(), PortError> {
        self.delete(&person(owner)?, BotId::new_from_uuid(bot_id))
            .await
    }

    async fn contents(
        &self,
        owner: &UserId,
        bot_id: Uuid,
    ) -> Result<Option<BotContents>, PortError> {
        let owner = person(owner)?;
        let bot_id = BotId::new_from_uuid(bot_id);
        let agent = match self.bots.manageable_agent(owner.clone(), bot_id).await {
            Ok(agent) if belongs_to(&agent, &owner) => agent,
            Ok(_) | Err(BotError::NotFound(_) | BotError::Unauthorized) => return Ok(None),
            Err(error) => return Err(failed("reading a bot")(&error)),
        };
        Ok(Some(BotContents {
            instructions: agent.instructions,
            skills: self.skills_on(bot_id).await?,
            automations: self.automations.list(&owner, bot_id).await?,
        }))
    }

    async fn update(
        &self,
        owner: &UserId,
        bot_id: Uuid,
        changes: &BotChanges,
    ) -> Result<(), PortError> {
        let owner = person(owner)?;
        let bot_id = BotId::new_from_uuid(bot_id);
        if let Some(instructions) = &changes.instructions {
            let patch = PatchAgentRequest {
                instructions: Some(instructions.clone()),
                ..PatchAgentRequest::default()
            };
            self.bots
                .patch_agent(owner.clone(), bot_id, patch)
                .await
                .map_err(|error| failed("changing instructions")(&error))?;
        }
        if let Some(skills) = &changes.skills {
            let now = self.skills_on(bot_id).await?;
            for skill in now.symmetric_difference(skills) {
                self.skills
                    .set(bot_id, *skill, skills.contains(skill))
                    .await
                    .map_err(|error| failed("changing a skill set")(&error))?;
            }
        }
        self.automations
            .write(&owner, bot_id, &changes.automations)
            .await
    }
}
