//! The parts of Lark's objects Macro reads.

use super::at;
use crate::media::mime_of;
use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, MediaPresentation, MediaShape};
use messenger_bot_core::bot::{
    BotError, BotEvent, BotMessage, BotPerson, BotResult, RemoteFile, SentMessage,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

pub(super) const RATE_LIMITED: i64 = 99_991_400;

/// Every answer. The bot's information is beside `code`, all else in `data`.
#[derive(Deserialize)]
pub(super) struct Answer<T> {
    code: i64,
    #[serde(alias = "bot")]
    data: Option<T>,
}

impl<T> Answer<T> {
    /// The token stopped working before its time; the next call gets another.
    pub(super) const fn token_expired(&self) -> bool {
        matches!(self.code, 99_991_661 | 99_991_663 | 99_991_664 | 99_991_665)
    }

    pub(super) fn result(self, status: u16) -> BotResult<T> {
        if self.code == 0 {
            return self.data.ok_or_else(|| BotError::Unclear.into());
        }
        let expired = self.token_expired();
        Err(match self.code {
            // Refused before anything was done.
            _ if expired => BotError::Unreachable,
            RATE_LIMITED | 230_020 => BotError::RateLimited {
                retry_after: Duration::from_secs(5),
            },
            _ if status == 429 => BotError::RateLimited {
                retry_after: Duration::from_secs(5),
            },
            // Missing scope, or the bot, the app or the chat is restricted.
            99_991_672 | 230_006 | 230_013 | 230_018 | 230_027 | 230_035 | 232_025 | 232_034 => {
                BotError::Rejected {
                    code: "bot_not_allowed",
                }
            }
            230_002 | 230_034 | 232_009 => BotError::Rejected {
                code: "chat_not_found",
            },
            234_006 => BotError::Rejected {
                code: "file_too_large",
            },
            _ => BotError::Rejected {
                code: "messenger_refused",
            },
        }
        .into())
    }
}

/// An answer without content Macro reads.
#[derive(Deserialize)]
pub(super) struct Nothing {}

#[derive(Deserialize)]
pub(super) struct Bot {
    activate_status: i64,
    #[serde(default)]
    app_name: String,
}

impl Bot {
    /// Turned on in the company.
    pub(super) const fn is_active(&self) -> bool {
        self.activate_status == 2
    }

    pub(super) fn name(self) -> String {
        if self.app_name.trim().is_empty() {
            "Lark".to_owned()
        } else {
            self.app_name
        }
    }
}

/// One page of a list.
#[derive(Deserialize)]
pub(super) struct Page<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
    #[serde(default)]
    has_more: bool,
    page_token: Option<String>,
}

impl<T> Page<T> {
    pub(super) fn next_page(&self) -> Option<String> {
        self.page_token
            .clone()
            .filter(|token| self.has_more && !token.is_empty())
    }
}

pub(super) type Chats = Page<Chat>;
pub(super) type Members = Page<Member>;
/// Read one by one: a message of an unknown shape must not hold up the rest.
pub(super) type Messages = Page<Value>;

#[derive(Deserialize)]
pub(super) struct Chat {
    pub chat_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    external: bool,
    #[serde(default)]
    chat_status: String,
}

impl Page<Chat> {
    /// Without closed groups, and external ones, which Lark keeps from apps.
    pub(super) fn usable(self) -> impl Iterator<Item = Chat> {
        self.items
            .into_iter()
            .filter(|chat| !chat.external && matches!(chat.chat_status.as_str(), "" | "normal"))
    }
}

impl Chat {
    pub(super) fn seen(self, at: DateTime<Utc>) -> BotEvent {
        BotEvent::Chat {
            title: if self.name.trim().is_empty() {
                self.chat_id.clone()
            } else {
                self.name
            },
            id: self.chat_id,
            kind: ExternalChatKind::Group,
            can_post: None,
            at,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Member {
    member_id: String,
    #[serde(default)]
    name: String,
}

impl Page<Member> {
    pub(super) fn names(self) -> impl Iterator<Item = (String, String)> {
        self.items
            .into_iter()
            .filter(|member| !member.name.is_empty())
            .map(|member| (member.member_id, member.name))
    }
}

#[derive(Deserialize)]
pub(super) struct ImageKey {
    pub image_key: String,
}

#[derive(Deserialize)]
pub(super) struct FileKey {
    pub file_key: String,
}

/// A message Lark accepted.
#[derive(Deserialize)]
pub(super) struct Sent {
    message_id: String,
    create_time: String,
}

impl Sent {
    pub(super) fn message(self) -> BotResult<SentMessage> {
        Ok(SentMessage {
            sent_at: at(&self.create_time).ok_or(BotError::Unclear)?,
            source_id: self.message_id,
        })
    }
}

#[derive(Deserialize)]
pub(super) struct Item {
    message_id: String,
    parent_id: Option<String>,
    msg_type: String,
    create_time: String,
    #[serde(default)]
    deleted: bool,
    sender: Sender,
    body: Option<Body>,
    #[serde(default)]
    mentions: Vec<Mention>,
}

#[derive(Deserialize)]
struct Sender {
    id: String,
    sender_type: String,
}

#[derive(Deserialize)]
struct Body {
    content: String,
}

#[derive(Deserialize)]
struct Mention {
    key: String,
    #[serde(default)]
    name: String,
}

impl Page<Value> {
    /// The start of the range is in whole seconds, so it repeats messages.
    pub(super) fn after(self, last: i64) -> impl Iterator<Item = Item> {
        self.items
            .into_iter()
            .filter_map(|item| serde_json::from_value::<Item>(item).ok())
            .filter(move |item| item.created() > last)
    }
}

/// `<type> <message id> <file key>`.
pub(super) fn parse_locator(locator: &str) -> Option<(&str, &str, &str)> {
    match locator.split(' ').collect::<Vec<_>>()[..] {
        [kind @ ("image" | "file"), message, key] => Some((kind, message, key)),
        _ => None,
    }
}

/// The readable text of a rich message, and the keys of its images.
fn rich(content: &Value) -> (String, Vec<&str>) {
    let mut lines = Vec::new();
    lines.extend(
        content["title"]
            .as_str()
            .filter(|title| !title.is_empty())
            .map(str::to_owned),
    );
    let mut images = Vec::new();
    for line in content["content"].as_array().into_iter().flatten() {
        let mut text = String::new();
        for part in line.as_array().into_iter().flatten() {
            let field = |name: &str| part[name].as_str().unwrap_or_default();
            match field("tag") {
                "text" | "md" | "code_block" => text.push_str(field("text")),
                "a" => {
                    text.push_str(field("text"));
                    if field("text") != field("href") {
                        text.push_str(&format!(" ({})", field("href")));
                    }
                }
                "at" => text.push_str(&format!("@{}", field("user_name"))),
                "img" => images.extend(part["image_key"].as_str()),
                _ => {}
            }
        }
        if !text.is_empty() {
            lines.push(text);
        }
    }
    (lines.join("\n"), images)
}

impl Item {
    pub(super) fn created(&self) -> i64 {
        self.create_time.parse().unwrap_or(0)
    }

    /// The person who wrote it, whose name has to be looked up.
    pub(super) fn person(&self) -> Option<String> {
        (self.sender.sender_type == "user").then(|| self.sender.id.clone())
    }

    fn file(&self, kind: &str, key: &str, mime: &str, filename: &str) -> RemoteFile {
        RemoteFile {
            locator: format!("{kind} {} {key}", self.message_id),
            mime: mime.to_owned(),
            filename: filename.to_owned(),
            size: 0,
            shape: MediaShape::default(),
            presentation: None,
        }
    }

    fn content(&self) -> (String, Vec<RemoteFile>) {
        let content: Value = self
            .body
            .as_ref()
            .and_then(|body| serde_json::from_str(&body.content).ok())
            .unwrap_or_default();
        let field = |name: &str| content[name].as_str().unwrap_or_default();
        let lasting = || MediaShape {
            duration_seconds: content["duration"]
                .as_u64()
                .and_then(|milliseconds| u32::try_from(milliseconds.div_ceil(1000)).ok()),
            ..MediaShape::default()
        };
        let image = |key: &str| self.file("image", key, "image/jpeg", "image.jpg");
        let file_key = field("file_key");
        let file = match self.msg_type.as_str() {
            "text" => {
                let mut text = field("text").to_owned();
                // The longest key first: `@_user_1` begins `@_user_10`.
                let mut mentions: Vec<_> = self.mentions.iter().collect();
                mentions.sort_by_key(|mention| std::cmp::Reverse(mention.key.len()));
                for mention in mentions {
                    text = text.replace(&mention.key, &format!("@{}", mention.name));
                }
                return (text, vec![]);
            }
            "post" => {
                let (text, images) = rich(&content);
                return (text, images.into_iter().map(image).collect());
            }
            "image" => image(field("image_key")),
            "file" => self.file(
                "file",
                file_key,
                mime_of(field("file_name")),
                field("file_name"),
            ),
            "audio" => RemoteFile {
                shape: lasting(),
                presentation: Some(MediaPresentation::VoiceNote),
                ..self.file("file", file_key, "audio/ogg", "voice.ogg")
            },
            "media" => RemoteFile {
                shape: lasting(),
                ..self.file("file", file_key, "video/mp4", field("file_name"))
            },
            // Lark gives no app a sticker's image; it is shown as unsupported.
            "sticker" => self.file("file", file_key, "application/x-sticker", "sticker"),
            "location" => {
                let place = format!(
                    "📍 {} {}, {}",
                    field("name"),
                    field("latitude"),
                    field("longitude")
                );
                return (place, vec![]);
            }
            _ => return (String::new(), vec![]),
        };
        (String::new(), vec![file])
    }

    /// The message, unless it is deleted, the app's own, or has nothing to
    /// show.
    pub(super) fn message(
        self,
        chat: &str,
        app_id: &str,
        names: &HashMap<String, String>,
    ) -> Option<BotMessage> {
        if self.deleted
            || self.sender.id == app_id
            || !matches!(self.sender.sender_type.as_str(), "user" | "app")
        {
            return None;
        }
        let (text, files) = self.content();
        if text.is_empty() && files.is_empty() {
            return None;
        }
        Some(BotMessage {
            chat: chat.to_owned(),
            sent_at: at(&self.create_time)?,
            sender: BotPerson {
                name: names.get(&self.sender.id).cloned(),
                id: self.sender.id,
            },
            source_id: self.message_id,
            text,
            reply_to: self.parent_id.filter(|id| !id.is_empty()),
            forwarded: false,
            files,
        })
    }
}
