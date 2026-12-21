//! AI tools for bot management.

mod configure_agent;
mod configure_bot;
mod create_bot;
mod delete_bot;
mod get_bot_webhooks;
mod issue_bot_credential;
mod list_agents;
mod list_bots;
mod manage_bot_channel_access;
mod types;

#[cfg(test)]
mod test;

use ai_toolset::{AsyncToolCollection, RequestContext, ToolCallError};
use bots_core::models::BotId;
use bots_core::personal_settings::PersonalBotSettingsReader;
use bots_core::ports::{BotError, BotService};
use bots_core::proposals::{BotCaller, BotChangeGate, PROPOSED_NOT_APPLIED, RequestedChange};
use configure_agent::ConfigureAgent;
use configure_bot::ConfigureBot;
use create_bot::CreateBot;
use delete_bot::DeleteBot;
use get_bot_webhooks::GetBotWebhooks;
use issue_bot_credential::IssueBotCredential;
use list_agents::ListAgents;
use list_bots::ListBots;
use manage_bot_channel_access::ManageBotChannelAccess;
use std::sync::Arc;
use uuid::Uuid;
use {
    entity_access_core::models::AccessError, entity_access_core::models::EntityAccessReceipt,
    entity_access_core::models::EntityType, entity_access_core::models::MemberParticipantRole,
    entity_access_core::ports::EntityAccessService,
};

pub use configure_agent::{AgentHarnessOption, ConfigureAgentResponse};
pub use list_agents::ListAgentsResponse;
pub use types::{
    ActionModeSummary, AgentChannelScopeSummary, AgentMcpScopeSummary, AgentMcpServerSummary,
    AgentSummary, BOT_WEBHOOK_SCOPE, BOT_WEBHOOK_SCOPE_HEADER, BOT_WEBHOOK_TOKEN_HEADER,
    BotOwnerSummary, BotPauseSummary, BotProposalSummary, BotSkillSummary, BotSummary, BotWebhook,
    CreatedBotChannelSetup, PersonalBotSummary,
};

/// Dependencies shared by bot-management AI tools.
pub struct BotToolContext<Svc, AccessSvc>
where
    Svc: BotService + BotChangeGate,
    AccessSvc: EntityAccessService,
{
    /// Bot domain service. Ownership and team-administration policy live here.
    pub service: Arc<Svc>,
    /// Entity access service used to verify channel membership at the edge.
    pub entity_access_service: Arc<AccessSvc>,
    /// What the owners of personal bots chose for them.
    pub personal_settings: Arc<dyn PersonalBotSettingsReader>,
    /// Public document-storage service base URL used to construct webhook URLs.
    pub document_storage_service_url: String,
    /// The agent the tools run for, named on the proposals they leave. Hosts
    /// running a specific agent set it with [`Self::with_actor`].
    pub actor: Option<BotId>,
}

impl<Svc, AccessSvc> Clone for BotToolContext<Svc, AccessSvc>
where
    Svc: BotService + BotChangeGate,
    AccessSvc: EntityAccessService,
{
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            entity_access_service: self.entity_access_service.clone(),
            personal_settings: self.personal_settings.clone(),
            document_storage_service_url: self.document_storage_service_url.clone(),
            actor: self.actor,
        }
    }
}

impl<Svc, AccessSvc> BotToolContext<Svc, AccessSvc>
where
    Svc: BotService + BotChangeGate,
    AccessSvc: EntityAccessService,
{
    /// Create a bot tool context.
    pub fn new(
        service: Svc,
        entity_access_service: AccessSvc,
        personal_settings: Arc<dyn PersonalBotSettingsReader>,
        document_storage_service_url: String,
    ) -> Self {
        Self {
            service: Arc::new(service),
            entity_access_service: Arc::new(entity_access_service),
            personal_settings,
            document_storage_service_url: document_storage_service_url
                .trim_end_matches('/')
                .to_string(),
            actor: None,
        }
    }

    /// Run the tools as agent `actor`.
    #[must_use]
    pub fn with_actor(mut self, actor: BotId) -> Self {
        self.actor = Some(actor);
        self
    }

    /// Verify that the request user is an active member of a channel.
    pub async fn require_channel_member(
        &self,
        request_context: &RequestContext,
        channel_id: Uuid,
    ) -> Result<EntityAccessReceipt<MemberParticipantRole>, ToolCallError> {
        self.entity_access_service
            .generate_entity_access_receipt::<MemberParticipantRole>(
                &request_context.user_id,
                None,
                &channel_id.to_string(),
                EntityType::Channel,
            )
            .await
            .map_err(channel_access_error)
    }

    /// Ask whether the tool may make `change`. A tool call always comes from a
    /// program, so a change to a personal bot is proposed to its owner, and the
    /// error says so.
    async fn hold_for_owner(
        &self,
        request_context: &RequestContext,
        action: &'static str,
        change: RequestedChange<'_>,
    ) -> Result<(), ToolCallError> {
        let held = self
            .service
            .hold_for_owner(
                request_context.user_id.clone(),
                BotCaller::Program { bot_id: self.actor },
                change,
            )
            .await
            .map_err(|error| bot_tool_error(action, error))?;
        match held {
            Some(proposal) => Err(ToolCallError {
                description: PROPOSED_NOT_APPLIED.to_owned(),
                internal_error: anyhow::anyhow!("held for the owner as proposal {}", proposal.id),
            }),
            None => Ok(()),
        }
    }
}

fn channel_access_error(error: AccessError) -> ToolCallError {
    let description = match error {
        AccessError::Unauthorized | AccessError::UnauthorizedWithMessage(_) => {
            "you must be a member of the channel to manage its bots"
        }
        AccessError::NotFound(_) => "channel not found",
        AccessError::BadRequest(_) => "invalid channel id",
        AccessError::Unavailable(_) | AccessError::Internal(_) => {
            "failed to verify channel membership"
        }
    };

    ToolCallError {
        description: description.to_string(),
        internal_error: error.into(),
    }
}

fn bot_tool_error(action: &'static str, error: BotError) -> ToolCallError {
    let description = match &error {
        BotError::BadRequest(message)
        | BotError::NotFound(message)
        | BotError::Unavailable(message) => message.clone(),
        BotError::Unauthorized => {
            "you do not have permission to manage this bot or its owning team".to_string()
        }
        BotError::AgentTeammateComputer
        | BotError::PersonalBotRefused(_)
        | BotError::OwnerOnly(_)
        | BotError::ChangedSince
        | BotError::Proposal(_) => error.to_string(),
        BotError::Repo(_) => format!("failed to {action}"),
    };

    ToolCallError {
        description,
        internal_error: error.into(),
    }
}

/// Create the bot-management AI toolset.
pub fn bot_toolset<Svc, AccessSvc>() -> AsyncToolCollection<BotToolContext<Svc, AccessSvc>>
where
    Svc: BotService + BotChangeGate,
    AccessSvc: EntityAccessService,
{
    AsyncToolCollection::new()
        .add_tool::<ListBots, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<CreateBot, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<IssueBotCredential, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<GetBotWebhooks, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<ManageBotChannelAccess, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<ConfigureBot, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<DeleteBot, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<ListAgents, BotToolContext<Svc, AccessSvc>>()
        .add_tool::<ConfigureAgent, BotToolContext<Svc, AccessSvc>>()
}
