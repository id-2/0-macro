//! One messenger's bot API, as Macro uses it.

use chrono::{DateTime, Utc};
use external_chat_core::models::{
    Capabilities, ExternalChatKind, ExternalChatProvider, MediaKind, MediaPresentation, MediaShape,
};
use rox_kms::SecretString;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
    time::Duration,
};
use uuid::Uuid;

/// Result of a call to a messenger.
pub type BotResult<T> = Result<T, rootcause::Report<BotError>>;

/// Why a messenger refused or did not answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BotError {
    /// A connection field is missing or malformed.
    #[error("{0}")]
    Invalid(&'static str),
    /// The token is wrong or was revoked.
    #[error("the messenger refused the bot's token")]
    Unauthorized,
    /// Another program reads this bot's events.
    #[error("another program already receives this bot's messages")]
    InUse,
    /// The messenger asked to wait.
    #[error("the messenger asked to wait")]
    RateLimited {
        /// How long.
        retry_after: Duration,
    },
    /// The request was refused for good; retrying does not help.
    #[error("the messenger refused the request: {code}")]
    Rejected {
        /// Stable code for the app and logs, never the messenger's own text.
        code: &'static str,
    },
    /// The request never reached the messenger; it is safe to repeat.
    #[error("the messenger could not be reached")]
    Unreachable,
    /// No usable answer; the messenger may have acted on the request.
    #[error("the messenger did not confirm the request")]
    Unclear,
}

impl BotError {
    /// Stable code for storage, logs and the app.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_input",
            Self::Unauthorized => "token_refused",
            Self::InUse => "bot_in_use",
            Self::RateLimited { .. } => "rate_limited",
            Self::Rejected { code } => code,
            Self::Unreachable | Self::Unclear => "messenger_unavailable",
        }
    }
}

/// A value the person enters to connect their bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBotField))]
pub struct ConnectField {
    /// Key in the connect request; the app words its label from it.
    pub name: &'static str,
    /// Hide it while typing; it is sealed and never shown again.
    pub secret: bool,
}

/// What a messenger's official bot API allows, for the person to read before
/// connecting.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBotDescriptor))]
pub struct BotDescriptor {
    /// The messenger.
    pub provider: ExternalChatProvider,
    /// What the person enters.
    pub fields: Vec<ConnectField>,
    /// Limits of a send.
    pub capabilities: Capabilities,
    /// The messenger lists the bot's chats. Otherwise a chat appears once
    /// something happens in it after the bot joined.
    pub lists_chats: bool,
    /// Edits made in the messenger reach Macro.
    pub reports_edits: bool,
    /// Deletions made in the messenger reach Macro.
    pub reports_deletions: bool,
}

/// The entered values, by [`ConnectField::name`].
pub struct ConnectFields(BTreeMap<String, SecretString>);

impl ConnectFields {
    /// Most bytes of one value.
    const LIMIT: usize = 2048;

    /// Take the values of a request, trimmed.
    pub fn new(fields: BTreeMap<String, String>) -> Self {
        Self(
            fields
                .into_iter()
                .map(|(name, value)| (name, SecretString::new(value.trim().to_owned())))
                .collect(),
        )
    }

    /// A required value.
    pub fn require(&self, name: &str) -> BotResult<&str> {
        self.0
            .get(name)
            .map(SecretString::expose)
            .filter(|value| !value.is_empty() && value.len() <= Self::LIMIT)
            .ok_or_else(|| BotError::Invalid("a required field is empty or too long").into())
    }
}

/// A bot whose token the messenger accepted.
pub struct BotIdentity {
    /// Origin of the API it belongs to.
    pub base_url: String,
    /// Its id at the messenger, the sender id of its own messages.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its public handle.
    pub username: Option<String>,
    /// It receives every message of its groups; `None` when the messenger
    /// does not say.
    pub reads_all_messages: Option<bool>,
    /// What later calls authenticate with, in the adapter's own format.
    pub secret: SecretString,
}

/// A connected bot, for one round of work.
pub struct BotConnection {
    /// Its account in Macro.
    pub account_id: Uuid,
    /// The messenger.
    pub provider: ExternalChatProvider,
    /// Origin of the API.
    pub base_url: String,
    /// Its id at the messenger.
    pub bot_id: String,
    /// See [`BotIdentity::secret`].
    pub secret: SecretString,
}

/// A chat its owner added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedChat {
    /// The messenger's id.
    pub id: String,
    /// When it was added; earlier messages are not part of it.
    pub since: DateTime<Utc>,
}

/// What to read next.
pub struct PollRequest<'a> {
    /// Where the last stored batch ended; `None` for a bot never read.
    pub cursor: Option<&'a str>,
    /// The chats its owner added, for a messenger read chat by chat.
    pub added: &'a [AddedChat],
    /// Wait at most this long for an event.
    pub wait: Duration,
}

/// Events read together, stored together with the cursor after them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    /// In the order they happened.
    pub events: Vec<BotEvent>,
    /// Where the next read starts; `None` or the same one when nothing is new.
    pub next_cursor: Option<String>,
}

/// Someone who wrote a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotPerson {
    /// Their id at the messenger.
    pub id: String,
    /// Their name there.
    pub name: Option<String>,
}

/// The type of a file the messenger says nothing about; its contents decide.
pub const UNKNOWN_MIME: &str = "application/x-unknown";

/// A file of a message, downloaded later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    /// What [`BotMessenger::download`] needs, at most 4 KiB.
    pub locator: String,
    /// MIME type, or [`UNKNOWN_MIME`]; one Macro does not import is shown as
    /// unsupported.
    pub mime: String,
    /// File name.
    pub filename: String,
    /// Declared size in bytes, 0 when unknown.
    pub size: u64,
    /// Declared pixel size and length.
    pub shape: MediaShape,
    /// Sticker, GIF or voice note.
    pub presentation: Option<MediaPresentation>,
}

/// A message someone wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotMessage {
    /// Its chat.
    pub chat: String,
    /// Its id, unique in the chat.
    pub source_id: String,
    /// Who wrote it.
    pub sender: BotPerson,
    /// Text or caption.
    pub text: String,
    /// When.
    pub sent_at: DateTime<Utc>,
    /// The message it answers.
    pub reply_to: Option<String>,
    /// It was forwarded from elsewhere.
    pub forwarded: bool,
    /// Attached files.
    pub files: Vec<RemoteFile>,
}

/// Something that happened in one of the bot's chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotEvent {
    /// The bot is in this chat; comes before the chat's messages.
    Chat {
        /// Its id.
        id: String,
        /// Group or direct chat.
        kind: ExternalChatKind,
        /// Its name.
        title: String,
        /// The bot may write; `None` when the event does not say.
        can_post: Option<bool>,
        /// When this was true.
        at: DateTime<Utc>,
    },
    /// The bot is not in the chat any more.
    Left {
        /// The chat's id.
        chat: String,
    },
    /// The messenger gave the chat another id.
    Moved {
        /// The id until now.
        from: String,
        /// The id from now on.
        to: String,
    },
    /// A new message.
    Message(BotMessage),
    /// The text of a message changed.
    Edited {
        /// Its chat.
        chat: String,
        /// Its id.
        source_id: String,
        /// The new text.
        text: String,
        /// When.
        at: DateTime<Utc>,
    },
    /// A message was deleted.
    Deleted {
        /// Its chat.
        chat: String,
        /// Its id.
        source_id: String,
        /// When.
        at: DateTime<Utc>,
    },
}

/// A message the messenger accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentMessage {
    /// Its id in the chat.
    pub source_id: String,
    /// When the messenger stamped it.
    pub sent_at: DateTime<Utc>,
}

/// A file to send.
pub struct OutgoingFile {
    /// Category.
    pub kind: MediaKind,
    /// MIME type.
    pub mime: String,
    /// File name.
    pub filename: String,
    /// Contents.
    pub bytes: Vec<u8>,
    /// Text under it.
    pub caption: Option<String>,
}

/// One messenger's bot API. Adapters never log or return its responses'
/// text, which can quote messages or tokens.
#[async_trait::async_trait]
pub trait BotMessenger: Send + Sync {
    /// What it allows.
    fn descriptor(&self) -> BotDescriptor;
    /// Check the entered values with the messenger. Changes nothing there,
    /// except that a messenger without ready bots gets one registered, the
    /// same one each time.
    async fn identify(&self, fields: &ConnectFields) -> BotResult<BotIdentity>;
    /// Read the events after the cursor. Reading may confirm the events
    /// before it, so a cursor is passed only once its batch is stored.
    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch>;
    /// Send a text, optionally as an answer to a message.
    async fn send_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage>;
    /// Send one file.
    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage>;
    /// Replace the text of a message the bot sent.
    async fn edit_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()>;
    /// Delete a message the bot sent.
    async fn delete_message(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
    ) -> BotResult<()>;
    /// Download a file of at most `limit` bytes.
    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>>;
}

/// The messengers this deployment turned on. Empty by default.
#[derive(Clone, Default)]
pub struct Messengers(HashMap<ExternalChatProvider, Arc<dyn BotMessenger>>);

impl Messengers {
    /// Register adapters under the messenger each describes.
    pub fn new(adapters: impl IntoIterator<Item = Arc<dyn BotMessenger>>) -> Self {
        Self(
            adapters
                .into_iter()
                .map(|adapter| (adapter.descriptor().provider, adapter))
                .collect(),
        )
    }

    /// The adapter of a messenger that is on.
    pub fn get(&self, provider: ExternalChatProvider) -> Option<&dyn BotMessenger> {
        self.0.get(&provider).map(AsRef::as_ref)
    }

    /// The messengers that are on, in a stable order.
    pub fn descriptors(&self) -> Vec<BotDescriptor> {
        let mut descriptors: Vec<_> = self.0.values().map(|bot| bot.descriptor()).collect();
        descriptors.sort_by_key(|descriptor| <&'static str>::from(descriptor.provider));
        descriptors
    }

    /// The spellings of the messengers that are on, for queries.
    pub fn names(&self) -> Vec<String> {
        self.descriptors()
            .iter()
            .map(|descriptor| <&'static str>::from(descriptor.provider).to_owned())
            .collect()
    }

    /// No messenger is on.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
