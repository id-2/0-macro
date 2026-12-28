//! Storage and encryption the bot use cases need.
//!
//! Lock order: account, then chat, then child rows. Writes made while reading
//! events re-check the lease under the account's lock.

use crate::{
    bot::{AddedChat, Batch, SentMessage},
    models::{BotAccount, BotChat},
};
use async_trait::async_trait;
use external_chat_core::{
    models::{AddChat, AttachmentRef, ChatRef, ExternalChatProvider, MediaKind, MediaShape},
    ports::{ExternalChatResult, SendIntent, StoredSend},
};
use external_chat_core::{
    models::{DeliveryState, SendProgress},
    ports::{MutationTarget, SendingFacts},
};
use rox_kms::{SealedDirect, SecretString};
use rox_user_id::user_id::RoxUserIdStr;
use std::time::Duration;
use uuid::Uuid;

/// Seals a bot's token for its account row.
#[async_trait]
pub trait TokenCipher: Send + Sync {
    /// Encrypt, bound to the account and the messenger.
    async fn seal(
        &self,
        account: Uuid,
        provider: ExternalChatProvider,
        secret: SecretString,
    ) -> ExternalChatResult<SealedDirect>;
    /// Decrypt a token sealed for exactly this account and messenger.
    async fn open(
        &self,
        account: Uuid,
        provider: ExternalChatProvider,
        sealed: &SealedDirect,
    ) -> ExternalChatResult<SecretString>;
}

/// A checked bot to store.
pub struct NewAccount<'a> {
    /// Id from [`BotRepository::account_id`]; the token is sealed for it.
    pub id: Uuid,
    /// Owner.
    pub user: &'a RoxUserIdStr<'a>,
    /// The messenger.
    pub provider: ExternalChatProvider,
    /// Origin of its API.
    pub base_url: &'a str,
    /// The bot's id there.
    pub bot_id: &'a str,
    /// Its name.
    pub name: &'a str,
    /// Its public handle.
    pub username: Option<&'a str>,
    /// See [`BotAccount::reads_all_messages`].
    pub reads_all_messages: Option<bool>,
    /// The sealed token.
    pub token: SealedDirect,
}

/// A person's bots, their chats and their sends.
#[async_trait]
pub trait BotRepository: Send + Sync {
    /// The person's newest bot of each messenger; a connected one first.
    async fn accounts(&self, user: &RoxUserIdStr<'_>) -> ExternalChatResult<Vec<BotAccount>>;
    /// The person's newest bot at one messenger; a connected one first.
    async fn account(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
    ) -> ExternalChatResult<Option<BotAccount>>;
    /// Owner of an account.
    async fn account_owner(&self, account: Uuid) -> ExternalChatResult<Option<String>>;
    /// The id this bot had when the person connected it before, or a new one.
    async fn account_id(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        base_url: &str,
        bot_id: &str,
    ) -> ExternalChatResult<Uuid>;
    /// Store a connected bot. `Conflict` when the person has another bot
    /// connected at this messenger, or another person has this one.
    async fn connect(&self, account: NewAccount<'_>) -> ExternalChatResult<BotAccount>;
    /// Forget the token of the person's connected bot at this generation,
    /// fail what waits for it and drop the names of chats never added.
    /// Added chats and their messages stay. `false` if it was not connected.
    async fn disconnect(
        &self,
        user: &RoxUserIdStr<'_>,
        provider: ExternalChatProvider,
        generation: i64,
    ) -> ExternalChatResult<bool>;
    /// The chats of an account, the most recently active first.
    async fn chats(&self, account: Uuid) -> ExternalChatResult<Vec<BotChat>>;
    /// Whether the account can write in each of `chats`, in order.
    async fn sending_facts(
        &self,
        account: Uuid,
        chats: &[ChatRef],
    ) -> ExternalChatResult<Vec<SendingFacts>>;
    /// Names of the stored people of a chat, with the Macro user they are.
    async fn person_names(
        &self,
        chat: Uuid,
        persons: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, String)>>;
    /// Add one of the bot's chats as its owner's external chat; adding it
    /// again returns the existing one. Checks that the bot is in it.
    async fn adopt(
        &self,
        user: &RoxUserIdStr<'_>,
        account: &BotAccount,
        request: &AddChat,
    ) -> ExternalChatResult<ChatRef>;
    /// Stop reading and sending in a chat; its messages stay.
    async fn detach(&self, chat: &ChatRef) -> ExternalChatResult<()>;
    /// See `ChatProvider::mutation_target`.
    async fn mutation_target(
        &self,
        chat: &ChatRef,
        message: Uuid,
    ) -> ExternalChatResult<Option<MutationTarget>>;
    /// See `ChatProvider::stored_send`.
    async fn stored_send(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        idempotency_key: Uuid,
    ) -> ExternalChatResult<Option<StoredSend>>;
    /// See `ChatProvider::enqueue_send`.
    async fn enqueue_send(&self, intent: SendIntent<'_>) -> ExternalChatResult<SendProgress>;
    /// See `ChatProvider::open_sends`.
    async fn open_sends(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
    ) -> ExternalChatResult<Vec<SendProgress>>;
    /// See `ChatProvider::sends_for`.
    async fn sends_for(
        &self,
        chat: Uuid,
        user: &RoxUserIdStr<'_>,
        ids: &[Uuid],
    ) -> ExternalChatResult<Vec<SendProgress>>;
    /// See `ChatProvider::delivery_states`.
    async fn delivery_states(
        &self,
        chat: Uuid,
        viewer: &str,
        messages: &[Uuid],
    ) -> ExternalChatResult<Vec<(Uuid, DeliveryState)>>;
}

/// A connected account as a worker claims it.
#[derive(Debug, Clone)]
pub struct WorkAccount {
    /// Account id.
    pub id: Uuid,
    /// The messenger.
    pub provider: ExternalChatProvider,
    /// Origin of its API.
    pub base_url: String,
    /// The bot's id there.
    pub bot_id: String,
    /// The sealed token.
    pub token: SealedDirect,
    /// Generation the claim was made at.
    pub generation: i64,
}

/// An account whose events this replica reads until the lease ends.
#[derive(Debug, Clone)]
pub struct ClaimedPoll {
    /// The account.
    pub account: WorkAccount,
    /// Fences writes against a replica that took over.
    pub lease: Uuid,
    /// Where the last stored batch ended.
    pub cursor: Option<String>,
    /// The added chats.
    pub added: Vec<AddedChat>,
}

/// Why reading stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollEnd {
    /// The round is over; read again at once.
    Continue,
    /// Read again after a pause that grows with every failure in a row.
    Retry {
        /// [`crate::bot::BotError::code`].
        code: &'static str,
        /// Wait at least this long.
        at_least: Duration,
    },
    /// The token does not work any more: forget it and tell the owner.
    SignedOut,
}

/// What a claimed send asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutgoingContent {
    /// A text.
    Text {
        /// Text.
        text: String,
        /// Message it answers.
        reply_to: Option<String>,
    },
    /// A staged file.
    File {
        /// The staged bytes.
        blob: Uuid,
        /// Category.
        kind: MediaKind,
        /// MIME type.
        mime: String,
        /// File name.
        filename: String,
        /// Text under it.
        caption: Option<String>,
        /// Message it answers.
        reply_to: Option<String>,
    },
    /// New text for a sent message.
    Edit {
        /// The message.
        source_id: String,
        /// Text.
        text: String,
    },
    /// Delete a sent message.
    Delete {
        /// The message.
        source_id: String,
    },
}

/// A send only this replica dispatches.
#[derive(Debug, Clone)]
pub struct ClaimedSend {
    /// Send id.
    pub id: Uuid,
    /// External chat.
    pub chat_id: Uuid,
    /// The messenger's chat id.
    pub remote_chat: String,
    /// The bot that sends.
    pub account: WorkAccount,
    /// Content.
    pub content: OutgoingContent,
    /// Trace of the request that recorded it.
    pub traceparent: Option<String>,
}

/// What became of a dispatched send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    /// Accepted; a new message carries its id.
    Accepted(Option<SentMessage>),
    /// Not dispatched; try again after the pause.
    NotSent {
        /// Pause.
        after: Duration,
    },
    /// May have been sent; never sent again.
    Unknown,
    /// Refused.
    Rejected {
        /// Stable code.
        code: &'static str,
    },
}

/// An attachment only this replica downloads.
#[derive(Debug, Clone)]
pub struct ClaimedDownload {
    /// The attachment.
    pub attachment: AttachmentRef,
    /// The bot that can read it.
    pub account: WorkAccount,
    /// See [`crate::bot::RemoteFile::locator`].
    pub locator: String,
    /// MIME type.
    pub mime: String,
}

/// The queues behind the workers; every claim is exclusive across replicas.
#[async_trait]
pub trait BotWork: Send + Sync {
    /// Lease due accounts of `providers` for `lease`.
    async fn claim_polls(
        &self,
        providers: &[String],
        limit: i64,
        lease: Duration,
    ) -> ExternalChatResult<Vec<ClaimedPoll>>;
    /// Store a batch and its cursor together. `Fenced` when the lease ended
    /// or the account changed: nothing is stored.
    async fn store_batch(&self, poll: &ClaimedPoll, batch: &Batch) -> ExternalChatResult<()>;
    /// Give the lease back.
    async fn end_poll(&self, poll: &ClaimedPoll, end: PollEnd) -> ExternalChatResult<()>;
    /// Expire old intents, mark sends without an outcome unknown, and claim
    /// the first waiting send of each chat, recorded as dispatched. An account
    /// with several sends in flight waits, so that one slow server does not
    /// hold up everyone's.
    async fn claim_sends(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedSend>>;
    /// Bytes of a staged file; `None` once it is gone.
    async fn staged_bytes(&self, blob: Uuid) -> ExternalChatResult<Option<Vec<u8>>>;
    /// Record what became of a claimed send; an accepted one becomes the
    /// chat's message, edit or deletion.
    async fn settle_send(
        &self,
        send: &ClaimedSend,
        outcome: &SendOutcome,
    ) -> ExternalChatResult<()>;
    /// Claim waiting downloads.
    async fn claim_downloads(
        &self,
        providers: &[String],
        limit: i64,
    ) -> ExternalChatResult<Vec<ClaimedDownload>>;
    /// Hand downloaded bytes over to the static file import, as `mime`.
    async fn store_download(
        &self,
        download: &ClaimedDownload,
        mime: &str,
        shape: MediaShape,
        bytes: &[u8],
    ) -> ExternalChatResult<()>;
    /// Retry later, or show the attachment as unavailable.
    async fn fail_download(
        &self,
        download: &ClaimedDownload,
        permanent: bool,
    ) -> ExternalChatResult<()>;
}
