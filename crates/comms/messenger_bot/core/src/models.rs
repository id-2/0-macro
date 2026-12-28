//! A person's bot and its chats, as the web app sees them.

use crate::bot::BotDescriptor;
use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, ExternalChatProvider};
use serde::Serialize;
use uuid::Uuid;

/// Whether Macro may use the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, strum::IntoStaticStr, strum::EnumString)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBotState))]
pub enum BotState {
    /// Read and sendable.
    Connected,
    /// The messenger refused the token; the owner has to connect again.
    SignedOut,
    /// Its owner disconnected it.
    Disconnected,
}

/// A bot a person connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBotAccount))]
pub struct BotAccount {
    /// Account id.
    pub id: Uuid,
    /// The person who connected it, the only one who sends with it.
    pub user_id: String,
    /// The messenger.
    pub provider: ExternalChatProvider,
    /// Address of the messenger's server the bot belongs to.
    pub server: String,
    /// The bot's id at the messenger.
    pub bot_id: String,
    /// Its name.
    pub name: String,
    /// Its public handle, without `@`.
    pub username: Option<String>,
    /// It receives every message of its groups; `null` when the messenger
    /// does not say.
    pub reads_all_messages: Option<bool>,
    /// Current state.
    pub state: BotState,
    /// Changes with every connect and disconnect; a disconnect names it.
    pub generation: i64,
    /// When it was last connected.
    pub connected_at: DateTime<Utc>,
    /// The last time its events were read; `null` before the first read.
    pub last_synced_at: Option<DateTime<Utc>>,
    /// Why reading does not work now: a stable code, `null` while it works.
    pub last_error: Option<String>,
}

/// The messengers that are on, and the caller's bots.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBots))]
pub struct BotsView {
    /// Messengers this deployment turned on; empty when none is.
    pub messengers: Vec<BotDescriptor>,
    /// The caller's newest bot of each messenger, in any state.
    pub accounts: Vec<BotAccount>,
}

/// A chat the caller's bot is or was in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "schema", derive(utoipa::ToSchema))]
#[cfg_attr(feature = "schema", schema(as = MessengerBotChat))]
pub struct BotChat {
    /// `remoteId` to add it with.
    pub remote_id: String,
    /// Group or direct chat.
    pub kind: ExternalChatKind,
    /// Its name at the messenger.
    pub name: String,
    /// The bot is in it.
    pub member: bool,
    /// The bot may write in it.
    pub can_post: bool,
    /// When something last happened in it.
    pub last_activity_at: DateTime<Utc>,
    /// The external chat, once added.
    pub chat_id: Option<Uuid>,
}

/// The id a bot's chat has as an external chat: two bots of one person can be
/// in the same chat, and each has its own view of it.
pub fn external_remote_id(account: Uuid, chat: &str) -> String {
    format!("{account}:{chat}")
}

/// The account and the messenger's own chat id behind
/// [`external_remote_id`].
pub fn parse_remote_id(remote_id: &str) -> Option<(Uuid, &str)> {
    let (account, chat) = remote_id.split_once(':')?;
    if chat.is_empty() {
        return None;
    }
    Some((Uuid::try_parse(account).ok()?, chat))
}

/// Namespace of the people of bot chats.
const PERSON_NAMESPACE: Uuid = Uuid::from_u128(0x7d0c_3f5e_91a2_4c6b_8e47_51b9_d2f6_0a38);

/// The stored person behind a messenger's user id in one chat. Derived, so
/// every event about someone reaches the same row.
pub fn person_id(chat: Uuid, remote: &str) -> Uuid {
    let mut name = chat.as_bytes().to_vec();
    name.extend_from_slice(remote.as_bytes());
    Uuid::new_v5(&PERSON_NAMESPACE, &name)
}

#[cfg(test)]
mod test;
