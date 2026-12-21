//! Bots made from catalog templates, through the services that own bots,
//! skills and connections.
//!
//! Automations belong to the routine service, which runs in another process.
//! Until [`BotAutomations`] reaches it, [`AutomationsUnavailable`] refuses a
//! template that has any before a bot is created.

use std::{collections::BTreeSet, sync::Arc};

use bot_id::BotId;
use bots_core::{
    models::{
        Agent, AgentChannelScope, AgentMcpServers, BotOwner, CreateAgentRequest, MAX_PERSONAL_BOTS,
        PERSONAL_BOT_HARNESS, PERSONAL_BOT_MODEL, PatchAgentRequest,
    },
    ports::{BotError, BotService, PersonalBotRefusal},
};
use connectors_core::{
    models::{ConnectorKey, Status},
    service::ConnectionManagementService,
};
use extensions::domain::{
    bot_template::{
        BotChanges, BotContents, BotTemplateInstaller, CreateBotError, CreatedBot, NewAutomation,
        NewBot,
    },
    models::{PortError, UserId},
};
use rox_user_id::user_id::RoxUserIdStr;
use skills_core::ports::BotSkillSetRepo;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// The automations of a personal bot, as the routine service keeps them.
#[async_trait::async_trait]
pub trait BotAutomations: Send + Sync + 'static {
    /// Whether automations can be written now. Asked before a bot is created.
    fn available(&self) -> bool;

    /// Create or replace automations under their own ids, with their block
    /// reasons and switched on by nobody.
    async fn write(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
        automations: &[NewAutomation],
    ) -> Result<(), PortError>;

    /// The bot's automations by id.
    async fn list(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<
        std::collections::BTreeMap<Uuid, extensions::domain::bot_template::AutomationContent>,
        PortError,
    >;
}

/// Stands in where the routine service is not reachable.
pub struct AutomationsUnavailable;

/// A template with automations was refused.
#[derive(Debug, thiserror::Error)]
#[error("bot automations cannot be written from this service")]
struct NoAutomations;

#[async_trait::async_trait]
impl BotAutomations for AutomationsUnavailable {
    fn available(&self) -> bool {
        false
    }

    async fn write(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
        _: &[NewAutomation],
    ) -> Result<(), PortError> {
        Err(PortError::new(NoAutomations))
    }

    async fn list(
        &self,
        _: &RoxUserIdStr<'static>,
        _: BotId,
    ) -> Result<
        std::collections::BTreeMap<Uuid, extensions::domain::bot_template::AutomationContent>,
        PortError,
    > {
        Ok(std::collections::BTreeMap::new())
    }
}

/// Installs bot templates over the bot, skill and connection services.
pub struct BotServicesInstaller<Bots, Connections> {
    bots: Bots,
    skills: Arc<dyn BotSkillSetRepo>,
    /// `None` where no connection can exist, so every needed one is missing.
    connections: Option<Connections>,
    automations: Arc<dyn BotAutomations>,
}

impl<Bots, Connections> BotServicesInstaller<Bots, Connections> {
    /// Compose the services at the service root.
    pub fn new(
        bots: Bots,
        skills: Arc<dyn BotSkillSetRepo>,
        connections: Option<Connections>,
        automations: Arc<dyn BotAutomations>,
    ) -> Self {
        Self {
            bots,
            skills,
            connections,
            automations,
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
        if bot.automations.is_empty() {
            return Ok(());
        }
        self.automations
            .write(owner, bot_id, &bot.automations)
            .await
    }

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
impl<Bots: BotService, Connections: ConnectionManagementService> BotTemplateInstaller
    for BotServicesInstaller<Bots, Connections>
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
        let listed = connections
            .list(&person(owner)?)
            .await
            .map_err(|error| failed("listing connections")(&error))?;
        Ok(listed
            .iter()
            .filter(|connector| connector.status() == Status::Connected)
            .filter_map(|connector| match connector.key() {
                ConnectorKey::App(app) => Some(app.to_string()),
                ConnectorKey::Server(_) => None,
            })
            .filter(|app| apps.contains(app))
            .collect())
    }

    async fn create(&self, owner: &UserId, bot: &NewBot) -> Result<CreatedBot, CreateBotError> {
        if !bot.automations.is_empty() && !self.automations.available() {
            return Err(PortError::new(NoAutomations).into());
        }
        // A built-in agent's handle is as taken as another bot's.
        if bot_id::system_bot_by_handle(&bot.handle).is_some() {
            return Err(CreateBotError::HandleTaken);
        }
        let owner = person(owner)?;
        // The bot service picks the id itself, so `bot.id` goes unused: a bot
        // created just before this process dies stays, and its owner has to
        // delete it.
        let request = CreateAgentRequest {
            team_id: None,
            harness_id: None,
            name: bot.name.clone(),
            handle: bot.handle.clone(),
            description: Some(bot.description.clone()),
            avatar_url: Some(bot.avatar.clone()),
            instructions: bot.instructions.clone(),
            harness: PERSONAL_BOT_HARNESS.to_owned(),
            default_model: PERSONAL_BOT_MODEL.to_owned(),
            channel_scope: AgentChannelScope::All,
            channel_ids: Vec::new(),
            mcp: AgentMcpServers::OwnerConnections,
            auto_accept_permissions: None,
            is_coding: false,
        };
        let created = match self.bots.create_agent(owner.clone(), request).await {
            Ok(created) => created,
            Err(BotError::PersonalBotRefused(PersonalBotRefusal::LimitReached)) => {
                return Err(CreateBotError::LimitReached);
            }
            Err(BotError::PersonalBotRefused(PersonalBotRefusal::HandleTaken)) => {
                return Err(CreateBotError::HandleTaken);
            }
            Err(error) => return Err(failed("creating a bot")(&error).into()),
        };

        let bot_id = created.bot.id;
        if let Err(error) = self.equip(&owner, bot_id, bot).await {
            // A bot without its skills or automations is not what was confirmed.
            self.delete(&owner, bot_id).await?;
            return Err(error.into());
        }
        Ok(CreatedBot {
            bot_id: bot_id.as_uuid(),
        })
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
        if !changes.automations.is_empty() && !self.automations.available() {
            return Err(PortError::new(NoAutomations));
        }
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
        if changes.automations.is_empty() {
            return Ok(());
        }
        self.automations
            .write(&owner, bot_id, &changes.automations)
            .await
    }
}
