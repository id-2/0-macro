//! A bot's chats as external chats. Only the bot's owner sends; everyone the
//! chat is shared with reads.

use crate::{
    bot::Messengers,
    models::{BotState, external_remote_id, parse_remote_id},
    ports::BotRepository,
    service::connected,
};
use async_trait::async_trait;
use external_chat_core::{
    models::*,
    ports::{
        AccountRef, ChatProvider, ExternalChatResult, Members, MutationTarget, SendIntent,
        SendingFacts, StoredSend,
    },
    timeline::view::People,
};
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;
use uuid::Uuid;

/// Every messenger people reach through a bot of their own.
#[derive(Clone)]
pub struct BotChatProvider {
    messengers: Messengers,
    repository: Arc<dyn BotRepository>,
}

impl BotChatProvider {
    /// Wire adapters at the composition root.
    pub fn new(messengers: Messengers, repository: Arc<dyn BotRepository>) -> Self {
        Self {
            messengers,
            repository,
        }
    }
}

/// A messenger that is off offers nothing.
fn nothing() -> Capabilities {
    Capabilities {
        mutations: vec![],
        max_attachments: 0,
        attachment_types: vec![],
        ..Capabilities::default()
    }
}

#[async_trait]
impl ChatProvider for BotChatProvider {
    fn capabilities(&self, chat: &ChatRef) -> Capabilities {
        self.messengers
            .get(chat.provider)
            .map_or_else(nothing, |messenger| messenger.descriptor().capabilities)
    }

    /// A bot's text reaches the messenger as written; there is no roster to
    /// mention people from.
    fn validate_mentions(
        &self,
        _chat: &ChatRef,
        _text: &str,
        mentions: &[String],
    ) -> ExternalChatResult<()> {
        if mentions.is_empty() {
            Ok(())
        } else {
            Err(ExternalChatError::Invalid("people cannot be mentioned in this chat").into())
        }
    }

    async fn account(
        &self,
        provider: ExternalChatProvider,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Option<AccountRef>> {
        Ok(self
            .repository
            .account(user, provider)
            .await?
            .map(|account| AccountRef {
                id: account.id,
                user_id: account.user_id,
                // A messenger that was turned off cannot be sent to.
                connected: account.state == BotState::Connected
                    && self.messengers.get(provider).is_some(),
                identity: Some(account.bot_id),
                generation: account.generation,
            }))
    }

    async fn sending_facts(
        &self,
        account: &AccountRef,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<SendingFacts>> {
        self.repository.sending_facts(account.id, chats).await
    }

    async fn communities(
        &self,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<Option<CommunityReference>>> {
        Ok(vec![None; chats.len()])
    }

    async fn pictures(&self, chats: &[ChatRef]) -> ExternalChatResult<Vec<Option<Uuid>>> {
        Ok(vec![None; chats.len()])
    }

    /// A bot is not told who is in its groups.
    async fn members(&self, _chat: &ChatRef) -> ExternalChatResult<Option<Members>> {
        Ok(None)
    }

    async fn people(
        &self,
        chat: &ChatRef,
        _ids: &[String],
        persons: &[Uuid],
    ) -> ExternalChatResult<People> {
        let mut people = People::default();
        for (person, name) in self.repository.person_names(chat.id, persons).await? {
            people.name_person(person, name, None);
        }
        Ok(people)
    }

    /// Events arrive on their own; there is nothing to read again.
    async fn request_refresh(&self, _chat: &ChatRef, _viewer: &str) -> ExternalChatResult<()> {
        Ok(())
    }

    #[tracing::instrument(
        name = "messenger_bot.adopt",
        skip_all,
        err,
        fields(provider = request.provider.as_ref(), kind = request.kind.as_ref(), chat_id)
    )]
    async fn adopt(
        &self,
        user: &RoxUserIdStr<'_>,
        request: &AddChat,
    ) -> ExternalChatResult<ChatRef> {
        if self.messengers.get(request.provider).is_none() {
            return Err(ExternalChatError::Invalid("this messenger is not available").into());
        }
        let account = connected(self.repository.as_ref(), user, request.provider).await?;
        if !parse_remote_id(&request.remote_id).is_some_and(|(id, chat)| {
            id == account.id && external_remote_id(id, chat) == request.remote_id
        }) {
            return Err(ExternalChatError::CannotAdd(CannotAdd::NotInChatList).into());
        }
        let chat = self.repository.adopt(user, &account, request).await?;
        tracing::Span::current().record("chat_id", tracing::field::display(chat.id));
        Ok(chat)
    }

    async fn detach(&self, chat: &ChatRef) -> ExternalChatResult<()> {
        self.repository.detach(chat).await
    }

    async fn mutation_target(
        &self,
        chat: &ChatRef,
        message: Uuid,
    ) -> ExternalChatResult<Option<MutationTarget>> {
        self.repository.mutation_target(chat, message).await
    }

    async fn stored_send(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
        idempotency_key: Uuid,
    ) -> ExternalChatResult<Option<StoredSend>> {
        self.repository
            .stored_send(chat.id, user, idempotency_key)
            .await
    }

    async fn enqueue_send(&self, intent: SendIntent<'_>) -> ExternalChatResult<SendProgress> {
        self.repository.enqueue_send(intent).await
    }

    async fn open_sends(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.repository.open_sends(chat.id, user).await
    }

    async fn sends_for(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
        ids: &[Uuid],
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.repository.sends_for(chat.id, user, ids).await
    }

    async fn delivery_states(
        &self,
        chat: &ChatRef,
        viewer: &str,
        messages: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, DeliveryState)>> {
        self.repository
            .delivery_states(chat.id, viewer, messages)
            .await
    }
}
