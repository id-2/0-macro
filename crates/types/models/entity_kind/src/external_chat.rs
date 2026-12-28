//! What an [`crate::EntityType::ExternalChat`] is a chat of.

use serde::{Deserialize, Serialize};
use strum::{AsRefStr, Display, EnumString, IntoStaticStr};
use utoipa::ToSchema;

/// The messaging service an external chat lives in.
#[derive(
    Debug,
    Clone,
    Copy,
    Serialize,
    Deserialize,
    Display,
    PartialEq,
    Eq,
    Hash,
    EnumString,
    IntoStaticStr,
    AsRefStr,
    ToSchema,
)]
pub enum ExternalChatProvider {
    /// A WhatsApp account linked as a device.
    #[serde(rename = "whatsapp")]
    #[strum(serialize = "whatsapp")]
    WhatsApp,
    /// A person's own Telegram bot.
    #[serde(rename = "telegram")]
    #[strum(serialize = "telegram")]
    Telegram,
    /// A person's own MAX bot.
    #[serde(rename = "max")]
    #[strum(serialize = "max")]
    Max,
    /// A person's own VK Teams bot.
    #[serde(rename = "vk_teams")]
    #[strum(serialize = "vk_teams")]
    VkTeams,
    /// A person's own Bitrix24 chat bot.
    #[serde(rename = "bitrix24")]
    #[strum(serialize = "bitrix24")]
    Bitrix24,
    /// A person's own Lark (Feishu) app bot.
    #[serde(rename = "lark")]
    #[strum(serialize = "lark")]
    Lark,
}

impl ExternalChatProvider {
    /// The service's name as people know it.
    pub fn label(self) -> &'static str {
        match self {
            Self::WhatsApp => "WhatsApp",
            Self::Telegram => "Telegram",
            Self::Max => "MAX",
            Self::VkTeams => "VK Teams",
            Self::Bitrix24 => "Bitrix24",
            Self::Lark => "Lark",
        }
    }
}

/// Whether an external chat is a group or a one-to-one chat.
#[derive(
    Debug,
    Clone,
    Copy,
    Serialize,
    Deserialize,
    Display,
    PartialEq,
    Eq,
    Hash,
    EnumString,
    IntoStaticStr,
    AsRefStr,
    ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum ExternalChatKind {
    /// A group chat.
    Group,
    /// A direct chat with one person.
    Direct,
}
