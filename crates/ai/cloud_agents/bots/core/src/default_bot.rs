//! The personal bot every user starts with: created once, with a direct chat
//! pinned to the user's favorites.

use crate::{
    models::{
        AgentChannelScope, AgentMcpServers, BotId, CreateAgentRequest, DefaultBotClaim,
        DefaultBotState, DefaultBotStatus, PERSONAL_BOT_HARNESS, PERSONAL_BOT_MODEL,
    },
    ports::{BotError, DefaultBotRecords, DefaultBots},
};
use ai_toolset::action_policy::Wording;
use channels_core::{agent_dm::AgentDirectMessages, models::GetOrCreateChannelResponse};
use entity_kind::EntityType;
use favorites_core::{models::FavoritesError, ports::FavoritesService};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;

/// The default bot's handle, suffixed when the owner's team has it already.
/// The same in every language: it is what people type.
const DEFAULT_BOT_HANDLE: &str = "assistant";

/// How the default bot of an owner who reads `wording` is created. The name is
/// theirs to change.
pub(crate) fn default_bot_request(wording: Wording) -> CreateAgentRequest {
    let name = match wording {
        Wording::English => "Assistant",
        Wording::Russian => "Ассистент",
    };
    CreateAgentRequest {
        team_id: None,
        harness_id: None,
        name: name.to_owned(),
        handle: DEFAULT_BOT_HANDLE.to_owned(),
        description: None,
        avatar_url: None,
        instructions: String::new(),
        harness: PERSONAL_BOT_HARNESS.to_owned(),
        default_model: PERSONAL_BOT_MODEL.to_owned(),
        channel_scope: AgentChannelScope::All,
        channel_ids: Vec::new(),
        mcp: AgentMcpServers::OwnerConnections,
        auto_accept_permissions: None,
        is_coding: false,
    }
}

/// Opens a user's direct chat with a new bot of theirs.
#[async_trait::async_trait]
pub trait BotChats: Send + Sync + 'static {
    /// Open the user's chat with their bot and pin it. Safe to repeat.
    async fn open_pinned_chat(
        &self,
        user_id: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> anyhow::Result<()>;
}

/// [`BotChats`] over the channel and favorites domains.
pub struct PinnedBotChats<F> {
    direct_messages: Arc<dyn AgentDirectMessages>,
    favorites: Arc<F>,
}

impl<F> PinnedBotChats<F> {
    /// Compose the domains that own the chat and the pin.
    pub fn new(direct_messages: Arc<dyn AgentDirectMessages>, favorites: Arc<F>) -> Self {
        Self {
            direct_messages,
            favorites,
        }
    }
}

/// Builds a user's default bot from the bot, channel and favorites domains.
///
/// Every step can be repeated: a call that finds an earlier one unfinished
/// does what is missing, and one that finds it finished only reads.
pub struct DefaultBotSetup<B, F> {
    bots: B,
    chats: PinnedBotChats<F>,
}

impl<B, F> DefaultBotSetup<B, F> {
    /// Compose the domains that own the bot, its chat and the pin.
    pub fn new(bots: B, direct_messages: Arc<dyn AgentDirectMessages>, favorites: Arc<F>) -> Self {
        Self {
            bots,
            chats: PinnedBotChats::new(direct_messages, favorites),
        }
    }
}

#[async_trait::async_trait]
impl<F: FavoritesService> BotChats for PinnedBotChats<F> {
    async fn open_pinned_chat(
        &self,
        user_id: &RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> anyhow::Result<()> {
        let chat = self
            .direct_messages
            .get_or_create(user_id.clone(), bot_id)
            .await?;

        self.pin_chat(user_id, bot_id, &chat).await
    }
}

impl<F: FavoritesService> PinnedBotChats<F> {
    async fn pin_chat(
        &self,
        user_id: &RoxUserIdStr<'static>,
        bot_id: BotId,
        chat: &GetOrCreateChannelResponse,
    ) -> anyhow::Result<()> {
        let channel = EntityType::Channel.with_entity_str(&chat.channel_id);

        match self
            .favorites
            .add_favorite_with_established_access(user_id, &channel)
            .await
        {
            Ok(_) => Ok(()),
            // The favorites are full. The chat works without the pin, and
            // trying again would fail the same way.
            Err(FavoritesError::BadRequest(reason)) => {
                tracing::warn!(%bot_id, reason, "left a personal bot's chat unpinned");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}

impl<B: DefaultBotRecords, F: FavoritesService> DefaultBotSetup<B, F> {
    /// Finish the chats of a claim, reporting whether all of them are ready.
    /// The bots exist already, so a failure is logged and left to a later call.
    async fn finish(&self, user_id: &RoxUserIdStr<'static>, claim: &DefaultBotClaim) -> bool {
        // An owner can have several older bots. Wait until every chat
        // opens before showing pins: retrying a failed chat could otherwise
        // restore a pin the owner already removed.
        let mut chats = Vec::with_capacity(claim.personal_bot_ids.len());
        for &bot_id in &claim.personal_bot_ids {
            match self
                .chats
                .direct_messages
                .get_or_create(user_id.clone(), bot_id)
                .await
            {
                Ok(chat) => chats.push((bot_id, chat)),
                Err(error) => {
                    tracing::error!(?error, %bot_id, "failed to open a personal bot's chat")
                }
            }
        }
        if chats.len() != claim.personal_bot_ids.len() {
            return false;
        }
        for (bot_id, chat) in chats {
            if let Err(error) = self.chats.pin_chat(user_id, bot_id, &chat).await {
                tracing::error!(?error, %bot_id, "failed to pin a personal bot's chat");
                return false;
            }
        }

        self.bots
            .complete_default_bot(user_id.clone())
            .await
            .inspect_err(|error| tracing::error!(?error, "failed to record a finished default bot"))
            .is_ok()
    }
}

#[async_trait::async_trait]
impl<B: DefaultBotRecords, F: FavoritesService> DefaultBots for DefaultBotSetup<B, F> {
    async fn ensure_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotStatus, BotError> {
        let claim = self.bots.claim_default_bot(user_id.clone()).await?;
        let ready = claim.completed || self.finish(&user_id, &claim).await;

        Ok(DefaultBotStatus {
            state: if ready {
                DefaultBotState::Ready
            } else {
                DefaultBotState::Creating
            },
            bot_id: claim.bot_id,
        })
    }
}
