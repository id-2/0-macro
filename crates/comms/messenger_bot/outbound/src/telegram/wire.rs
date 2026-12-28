//! The parts of Telegram's objects Macro reads.

use super::source_id;
use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, MediaPresentation, MediaShape};
use messenger_bot_core::bot::{
    BotError, BotEvent, BotMessage, BotPerson, BotResult, RemoteFile, SentMessage,
};
use serde::Deserialize;
use std::time::Duration;

/// Updates asked for.
pub(super) const UPDATES: [&str; 5] = [
    "message",
    "edited_message",
    "channel_post",
    "edited_channel_post",
    "my_chat_member",
];
/// The edited message has no text of its own.
pub(super) const NO_TEXT: &str = "message_has_no_text";
/// The edit changes nothing.
pub(super) const NOT_MODIFIED: &str = "message_not_modified";

/// Every answer's envelope.
#[derive(Deserialize)]
pub(super) struct Answer<T> {
    ok: bool,
    result: Option<T>,
    error_code: Option<u16>,
    #[serde(default)]
    description: String,
    parameters: Option<Parameters>,
}

#[derive(Deserialize)]
struct Parameters {
    retry_after: Option<u64>,
}

impl<T> Answer<T> {
    /// The result, or why there is none. Descriptions are matched, never kept.
    pub(super) fn result(self, status: u16) -> BotResult<T> {
        if self.ok {
            return self.result.ok_or_else(|| BotError::Unclear.into());
        }
        let text = self.description.to_ascii_lowercase();
        Err(match self.error_code.unwrap_or(status) {
            // A malformed token answers 404.
            401 | 404 => BotError::Unauthorized,
            409 => BotError::InUse,
            429 => BotError::RateLimited {
                retry_after: Duration::from_secs(
                    self.parameters
                        .and_then(|parameters| parameters.retry_after)
                        .unwrap_or(5)
                        .min(3600),
                ),
            },
            403 => BotError::Rejected {
                code: "bot_not_allowed",
            },
            code if code >= 500 => BotError::Unclear,
            _ if text.contains("message is not modified") => {
                BotError::Rejected { code: NOT_MODIFIED }
            }
            _ if text.contains("no text in the message") => BotError::Rejected { code: NO_TEXT },
            _ if text.contains("file is too big") => BotError::Rejected {
                code: "file_too_large",
            },
            _ if text.contains("chat not found") => BotError::Rejected {
                code: "chat_not_found",
            },
            _ if text.contains("not enough rights") || text.contains("chat_write_forbidden") => {
                BotError::Rejected {
                    code: "bot_not_allowed",
                }
            }
            _ => BotError::Rejected {
                code: "messenger_refused",
            },
        }
        .into())
    }
}

#[derive(Deserialize)]
pub(super) struct Me {
    pub id: i64,
    pub first_name: String,
    pub username: Option<String>,
    pub can_read_all_group_messages: Option<bool>,
}

#[derive(Deserialize)]
pub(super) struct WebhookInfo {
    #[serde(default)]
    pub url: String,
}

#[derive(Deserialize)]
pub(super) struct File {
    pub file_path: Option<String>,
}

/// A message the bot sent.
#[derive(Deserialize)]
pub(super) struct Sent {
    message_id: i64,
    date: i64,
}

impl Sent {
    pub(super) fn message(self, chat: i64) -> BotResult<SentMessage> {
        Ok(SentMessage {
            source_id: source_id(chat, self.message_id),
            sent_at: at(self.date).ok_or(BotError::Unclear)?,
        })
    }
}

fn at(seconds: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(seconds, 0)
}

#[derive(Deserialize)]
pub(super) struct Update {
    message: Option<Message>,
    edited_message: Option<Message>,
    channel_post: Option<Message>,
    edited_channel_post: Option<Message>,
    my_chat_member: Option<ChatMemberUpdated>,
}

impl Update {
    pub(super) fn events(self) -> Vec<BotEvent> {
        if let Some(message) = self.message.or(self.channel_post) {
            return message.written();
        }
        if let Some(message) = self.edited_message.or(self.edited_channel_post) {
            return message.edited().into_iter().collect();
        }
        self.my_chat_member
            .and_then(ChatMemberUpdated::event)
            .into_iter()
            .collect()
    }
}

#[derive(Deserialize)]
struct Chat {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    username: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
}

fn full_name(first: Option<&str>, last: Option<&str>) -> Option<String> {
    let name = [first, last]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!name.is_empty()).then_some(name)
}

impl Chat {
    fn name(&self) -> String {
        self.title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .or_else(|| full_name(self.first_name.as_deref(), self.last_name.as_deref()))
            .or_else(|| self.username.clone())
            .unwrap_or_else(|| self.id.to_string())
    }

    fn seen(&self, can_post: Option<bool>, at: DateTime<Utc>) -> BotEvent {
        BotEvent::Chat {
            id: self.id.to_string(),
            kind: if self.kind == "private" {
                ExternalChatKind::Direct
            } else {
                ExternalChatKind::Group
            },
            title: self.name(),
            can_post,
            at,
        }
    }
}

#[derive(Deserialize)]
struct User {
    id: i64,
    first_name: String,
    last_name: Option<String>,
    username: Option<String>,
}

#[derive(Deserialize)]
struct ChatMemberUpdated {
    chat: Chat,
    date: i64,
    new_chat_member: ChatMember,
}

#[derive(Deserialize)]
struct ChatMember {
    status: String,
    is_member: Option<bool>,
    can_send_messages: Option<bool>,
    can_post_messages: Option<bool>,
}

impl ChatMemberUpdated {
    fn event(self) -> Option<BotEvent> {
        let member = &self.new_chat_member;
        let channel = self.chat.kind == "channel";
        let can_post = match member.status.as_str() {
            "creator" => true,
            "administrator" => !channel || member.can_post_messages.unwrap_or(false),
            "member" => !channel,
            "restricted" if member.is_member.unwrap_or(false) => {
                member.can_send_messages.unwrap_or(false)
            }
            _ => {
                return Some(BotEvent::Left {
                    chat: self.chat.id.to_string(),
                });
            }
        };
        Some(self.chat.seen(Some(can_post), at(self.date)?))
    }
}

#[derive(Deserialize)]
struct Media {
    file_id: String,
    file_name: Option<String>,
    mime_type: Option<String>,
    file_size: Option<u64>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<u32>,
    #[serde(default)]
    is_animated: bool,
    #[serde(default)]
    is_video: bool,
}

impl Media {
    fn file(self, mime: &str, name: &str, presentation: Option<MediaPresentation>) -> RemoteFile {
        RemoteFile {
            locator: self.file_id,
            mime: self.mime_type.unwrap_or_else(|| mime.to_owned()),
            filename: self.file_name.unwrap_or_else(|| name.to_owned()),
            size: self.file_size.unwrap_or(0),
            shape: MediaShape {
                width: self.width,
                height: self.height,
                duration_seconds: self.duration,
            },
            presentation,
        }
    }
}

#[derive(Deserialize)]
struct Poll {
    question: String,
    options: Vec<PollOption>,
}

#[derive(Deserialize)]
struct PollOption {
    text: String,
}

#[derive(Deserialize)]
struct Location {
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct Contact {
    phone_number: String,
    first_name: String,
    last_name: Option<String>,
}

#[derive(Deserialize)]
struct ReplyTo {
    message_id: i64,
}

#[derive(Deserialize)]
struct Message {
    message_id: i64,
    date: i64,
    edit_date: Option<i64>,
    chat: Chat,
    from: Option<User>,
    /// A channel, or a group whose administrator writes anonymously.
    sender_chat: Option<Chat>,
    text: Option<String>,
    caption: Option<String>,
    reply_to_message: Option<ReplyTo>,
    forward_origin: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    photo: Vec<Media>,
    animation: Option<Media>,
    video: Option<Media>,
    video_note: Option<Media>,
    audio: Option<Media>,
    voice: Option<Media>,
    sticker: Option<Media>,
    document: Option<Media>,
    poll: Option<Poll>,
    location: Option<Location>,
    contact: Option<Contact>,
    migrate_to_chat_id: Option<i64>,
}

impl Message {
    /// The chat, then the message. A service line (joined, pinned, renamed)
    /// only tells about the chat.
    fn written(self) -> Vec<BotEvent> {
        let Some(sent_at) = at(self.date) else {
            return vec![];
        };
        if let Some(to) = self.migrate_to_chat_id {
            return vec![BotEvent::Moved {
                from: self.chat.id.to_string(),
                to: to.to_string(),
            }];
        }
        let mut events = vec![self.chat.seen(None, sent_at)];
        let chat = self.chat.id.to_string();
        let sender = match (&self.sender_chat, &self.from) {
            (Some(chat), _) => BotPerson {
                id: chat.id.to_string(),
                name: Some(chat.name()),
            },
            (None, Some(user)) => BotPerson {
                id: user.id.to_string(),
                name: full_name(Some(&user.first_name), user.last_name.as_deref())
                    .or_else(|| user.username.clone()),
            },
            (None, None) => BotPerson {
                id: chat.clone(),
                name: Some(self.chat.name()),
            },
        };
        let source_id = source_id(self.chat.id, self.message_id);
        let reply_to = self
            .reply_to_message
            .as_ref()
            .map(|reply| super::source_id(self.chat.id, reply.message_id));
        let forwarded = self.forward_origin.is_some();
        let (text, files) = self.content();
        if text.is_empty() && files.is_empty() {
            return events;
        }
        events.push(BotEvent::Message(BotMessage {
            chat,
            source_id,
            sender,
            text,
            sent_at,
            reply_to,
            forwarded,
            files,
        }));
        events
    }

    fn edited(self) -> Option<BotEvent> {
        let at = at(self.edit_date.unwrap_or(self.date))?;
        let chat = self.chat.id.to_string();
        let source_id = source_id(self.chat.id, self.message_id);
        // A live location moves by edits; its first position stays.
        if self.location.is_some() {
            return None;
        }
        Some(BotEvent::Edited {
            chat,
            source_id,
            text: self.content().0,
            at,
        })
    }

    fn content(self) -> (String, Vec<RemoteFile>) {
        // An animation also comes as a document, so the order matters.
        let file = if let Some(animation) = self.animation {
            Some(animation.file("video/mp4", "animation.mp4", Some(MediaPresentation::Gif)))
        } else if let Some(sticker) = self.sticker {
            let (mime, name) = match (sticker.is_animated, sticker.is_video) {
                (true, _) => ("application/x-tgsticker", "sticker.tgs"),
                (_, true) => ("video/webm", "sticker.webm"),
                _ => ("image/webp", "sticker.webp"),
            };
            Some(sticker.file(mime, name, Some(MediaPresentation::Sticker)))
        } else if let Some(voice) = self.voice {
            Some(voice.file("audio/ogg", "voice.ogg", Some(MediaPresentation::VoiceNote)))
        } else if let Some(video) = self.video.or(self.video_note) {
            Some(video.file("video/mp4", "video.mp4", None))
        } else if let Some(audio) = self.audio {
            Some(audio.file("audio/mpeg", "audio.mp3", None))
        } else if let Some(document) = self.document {
            Some(document.file("application/octet-stream", "file", None))
        } else {
            // Telegram lists a photo's sizes; the largest is the photo.
            self.photo
                .into_iter()
                .max_by_key(|size| {
                    u64::from(size.width.unwrap_or(0)) * u64::from(size.height.unwrap_or(0))
                })
                .map(|photo| photo.file("image/jpeg", "photo.jpg", None))
        };
        let text = self
            .text
            .or(self.caption)
            .or_else(|| {
                self.poll.map(|poll| {
                    let mut text = format!("📊 {}", poll.question);
                    for option in poll.options {
                        text.push_str("\n• ");
                        text.push_str(&option.text);
                    }
                    text
                })
            })
            .or_else(|| {
                self.contact.map(|contact| {
                    let name = full_name(Some(&contact.first_name), contact.last_name.as_deref())
                        .unwrap_or_default();
                    format!("👤 {name} {}", contact.phone_number)
                })
            })
            .or_else(|| {
                self.location
                    .map(|place| format!("📍 {}, {}", place.latitude, place.longitude))
            })
            .unwrap_or_default();
        (text, file.into_iter().collect())
    }
}
