//! The core's ports over this adapter's queries.

use super::*;
use async_trait::async_trait;
use external_chat_core::ports::{MutationTarget, SendIntent, SendingFacts, StoredSend};
use messenger_bot_core::{
    bot::Batch,
    models::{BotAccount, BotChat},
    ports::{
        BotRepository, BotWork, ClaimedDownload, ClaimedPoll, ClaimedSend, NewAccount, PollEnd,
        SendOutcome,
    },
};
use rox_user_id::user_id::RoxUserIdStr;
use std::time::Duration;

#[async_trait]
impl BotRepository for PgBotRepository {
    async fn accounts(&self, user: &RoxUserIdStr<'_>) -> ExternalChatResult<Vec<BotAccount>> {
        self.load_accounts(user, None).await
    }

    async fn account(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
    ) -> ExternalChatResult<Option<BotAccount>> {
        Ok(self.load_accounts(user, Some(provider)).await?.pop())
    }

    async fn account_owner(&self, account: Uuid) -> ExternalChatResult<Option<String>> {
        self.load_owner(account).await
    }

    async fn account_id(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        base_url: &str,
        bot_id: &str,
    ) -> ExternalChatResult<Uuid> {
        self.known_or_new_id(user, provider, base_url, bot_id).await
    }

    async fn connect(&self, account: NewAccount<'_>) -> ExternalChatResult<BotAccount> {
        self.store_account(account).await
    }

    async fn disconnect(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        generation: i64,
    ) -> ExternalChatResult<bool> {
        self.forget_account(user, provider, generation).await
    }

    async fn chats(&self, account: Uuid) -> ExternalChatResult<Vec<BotChat>> {
        self.load_chats(account).await
    }

    async fn sending_facts(
        &self,
        account: Uuid,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<SendingFacts>> {
        self.load_sending_facts(account, chats).await
    }

    async fn person_names(
        &self,
        chat: Uuid,
        persons: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, String)>> {
        self.load_person_names(chat, persons).await
    }

    async fn adopt(
        &self,
        user: &RoxUserIdStr<'_>,
        account: &BotAccount,
        request: &AddChat,
    ) -> ExternalChatResult<ChatRef> {
        self.add_chat(user, account, request).await
    }

    async fn detach(&self, chat: &ChatRef) -> ExternalChatResult<()> {
        self.detach_chat(chat).await
    }

    async fn mutation_target(
        &self,
        chat: &ChatRef,
        message: Uuid,
    ) -> ExternalChatResult<Option<MutationTarget>> {
        self.load_target(chat, message).await
    }

    async fn stored_send(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        idempotency_key: Uuid,
    ) -> ExternalChatResult<Option<StoredSend>> {
        self.load_stored_send(chat, user, idempotency_key).await
    }

    async fn enqueue_send(&self, intent: SendIntent<'_>) -> ExternalChatResult<SendProgress> {
        self.record_send(intent).await
    }

    async fn open_sends(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.load_open_sends(chat, user).await
    }

    async fn sends_for(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        ids: &[Uuid],
    ) -> ExternalChatResult<Vec<SendProgress>> {
        self.load_sends(chat, user, ids).await
    }

    async fn delivery_states(
        &self,
        chat: Uuid,
        viewer: &str,
        messages: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, DeliveryState)>> {
        self.load_deliveries(chat, viewer, messages).await
    }
}

#[async_trait]
impl BotWork for PgBotRepository {
    async fn claim_polls(
        &self,
        providers: &[String],
        limit: i64,
        lease: Duration,
    ) -> ExternalChatResult<Vec<ClaimedPoll>> {
        self.lease_accounts(providers, limit, lease).await
    }

    async fn store_batch(&self, poll: &ClaimedPoll, batch: &Batch) -> ExternalChatResult<()> {
        self.store_events(poll, batch).await
    }

    async fn end_poll(&self, poll: &ClaimedPoll, end: PollEnd) -> ExternalChatResult<()> {
        self.release_account(poll, end).await
    }

    async fn claim_sends(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedSend>> {
        self.lease_sends(providers, limit).await
    }

    async fn staged_bytes(&self, blob: Uuid) -> ExternalChatResult<Option<Vec<u8>>> {
        self.load_staged(blob).await
    }

    async fn settle_send(
        &self,
        send: &ClaimedSend,
        outcome: &SendOutcome,
    ) -> ExternalChatResult<()> {
        self.record_outcome(send, outcome).await
    }

    async fn claim_downloads(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedDownload>> {
        self.lease_downloads(providers, limit).await
    }

    async fn store_download(
        &self,
        download: &ClaimedDownload,
        mime: &str,
        shape: MediaShape,
        bytes: &[u8],
    ) -> ExternalChatResult<()> {
        self.keep_download(download, mime, shape, bytes).await
    }

    async fn fail_download(
        &self,
        download: &ClaimedDownload,
        permanent: bool,
    ) -> ExternalChatResult<()> {
        self.retry_download(download, permanent).await
    }
}
