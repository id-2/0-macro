//! Several providers behind one [`ChatProvider`]: every call goes to the
//! provider the chat lives in.

use super::{models::*, ports::*, timeline::view::People};
use async_trait::async_trait;
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;
use uuid::Uuid;

/// The providers one service instance serves.
#[derive(Clone)]
pub struct ChatProviders {
    whatsapp: Arc<dyn ChatProvider>,
    bots: Arc<dyn ChatProvider>,
}

impl ChatProviders {
    /// `whatsapp` serves WhatsApp chats, `bots` the chats of every messenger
    /// people reach through a bot of their own.
    pub fn new(whatsapp: Arc<dyn ChatProvider>, bots: Arc<dyn ChatProvider>) -> Self {
        Self { whatsapp, bots }
    }

    fn of(&self, provider: ExternalChatProvider) -> &dyn ChatProvider {
        match provider {
            ExternalChatProvider::WhatsApp => self.whatsapp.as_ref(),
            ExternalChatProvider::Telegram
            | ExternalChatProvider::Max
            | ExternalChatProvider::VkTeams
            | ExternalChatProvider::Bitrix24
            | ExternalChatProvider::Lark => self.bots.as_ref(),
        }
    }

    /// The provider of `chats`, which are all of one; `None` for none.
    fn of_all(&self, chats: &[ChatRef]) -> ExternalChatResult<Option<&dyn ChatProvider>> {
        let Some(first) = chats.first() else {
            return Ok(None);
        };
        if chats.iter().any(|chat| chat.provider != first.provider) {
            return Err(
                rootcause::report!("one call names chats of several providers")
                    .context(ExternalChatError::Internal),
            );
        }
        Ok(Some(self.of(first.provider)))
    }
}

#[async_trait]
impl ChatProvider for ChatProviders {
    fn capabilities(&self, chat: &ChatRef) -> Capabilities {
        self.of(chat.provider).capabilities(chat)
    }

    fn validate_mentions(
        &self,
        chat: &ChatRef,
        text: &str,
        mentions: &[String],
    ) -> ExternalChatResult<()> {
        self.of(chat.provider)
            .validate_mentions(chat, text, mentions)
    }

    async fn account(
        &self,
        provider: ExternalChatProvider,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Option<AccountRef>> {
        self.of(provider).account(provider, user).await
    }

    async fn sending_facts(
        &self,
        account: &AccountRef,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<SendingFacts>> {
        match self.of_all(chats)? {
            Some(provider) => provider.sending_facts(account, chats).await,
            None => Ok(vec![]),
        }
    }

    async fn communities(
        &self,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<Option<CommunityReference>>> {
        match self.of_all(chats)? {
            Some(provider) => provider.communities(chats).await,
            None => Ok(vec![]),
        }
    }

    async fn pictures(&self, chats: &[ChatRef]) -> ExternalChatResult<Vec<Option<Uuid>>> {
        match self.of_all(chats)? {
            Some(provider) => provider.pictures(chats).await,
            None => Ok(vec![]),
        }
    }

    async fn members(&self, chat: &ChatRef) -> ExternalChatResult<Option<Members>> {
        self.of(chat.provider).members(chat).await
    }

    async fn people(
        &self,
        chat: &ChatRef,
        ids: &[String],
        persons: &[Uuid],
    ) -> ExternalChatResult<People> {
        self.of(chat.provider).people(chat, ids, persons).await
    }

    async fn request_refresh(&self, chat: &ChatRef, viewer: &str) -> ExternalChatResult<()> {
        self.of(chat.provider).request_refresh(chat, viewer).await
    }

    async fn adopt(
        &self,
        user: &RoxUserIdStr<'_>,
        request: &AddChat,
    ) -> ExternalChatResult<ChatRef> {
        self.of(request.provider).adopt(user, request).await
    }

    async fn detach(&self, chat: &ChatRef) -> ExternalChatResult<()> {
        self.of(chat.provider).detach(chat).await
    }

    async fn mutation_target(
        &self,
        chat: &ChatRef,
        message: Uuid,
    ) -> ExternalChatResult<Option<MutationTarget>> {
        self.of(chat.provider).mutation_target(chat, message).await
    }

    async fn stored_send(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
        idempotency_key: Uuid,
    ) -> ExternalChatResult<Option<StoredSend>> {
        self.of(chat.provider)
            .stored_send(chat, user, idempotency_key)
            .await
    }

    async fn enqueue_send(&self, intent: SendIntent<'_>) -> ExternalChatResult<SendProgress> {
        self.of(intent.chat.provider).enqueue_send(intent).await
    }

    async fn open_sends(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.of(chat.provider).open_sends(chat, user).await
    }

    async fn sends_for(
        &self,
        chat: &ChatRef,
        user: &RoxUserIdStr<'_>,
        ids: &[Uuid],
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.of(chat.provider).sends_for(chat, user, ids).await
    }

    async fn delivery_states(
        &self,
        chat: &ChatRef,
        viewer: &str,
        messages: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, DeliveryState)>> {
        self.of(chat.provider)
            .delivery_states(chat, viewer, messages)
            .await
    }
}
