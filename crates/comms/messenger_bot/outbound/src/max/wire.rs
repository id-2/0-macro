//! The parts of MAX's objects Macro reads.

use crate::media::mime_of;
use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, MediaKind, MediaPresentation, MediaShape};
use messenger_bot_core::bot::{
    BotError, BotEvent, BotMessage, BotPerson, BotResult, RemoteFile, SentMessage,
};
use serde::Deserialize;
use std::time::Duration;

/// Updates asked for.
pub(super) const UPDATES: [&str; 8] = [
    "message_created",
    "message_edited",
    "message_removed",
    "bot_added",
    "bot_removed",
    "bot_started",
    "bot_stopped",
    "chat_title_changed",
];
/// The uploaded file is still being processed; nothing was posted.
pub(super) const NOT_READY: &str = "file_not_ready";
/// Marks a locator that is a video's token, not an address.
pub(super) const VIDEO: &str = "video:";

/// The body of a refused request.
#[derive(Deserialize, Default)]
pub(super) struct Refusal {
    #[serde(default)]
    code: String,
}

/// What a status other than 200 means. The answer's text is never kept.
pub(super) fn refusal(status: u16, body: Refusal) -> BotError {
    match status {
        401 => BotError::Unauthorized,
        429 => BotError::RateLimited {
            retry_after: Duration::from_secs(5),
        },
        500.. => BotError::Unclear,
        _ if body.code == "attachment.not.ready" => BotError::Rejected { code: NOT_READY },
        403 => BotError::Rejected {
            code: "bot_not_allowed",
        },
        _ if body.code == "chat.denied" => BotError::Rejected {
            code: "bot_not_allowed",
        },
        404 => BotError::Rejected {
            code: "chat_not_found",
        },
        _ => BotError::Rejected {
            code: "messenger_refused",
        },
    }
}

/// The answer to an edit or a deletion: 200 also when it failed.
#[derive(Deserialize)]
pub(super) struct Done {
    success: serde_json::Value,
}

impl Done {
    pub(super) fn result(self) -> BotResult<()> {
        if self.success == true {
            Ok(())
        } else {
            Err(BotError::Rejected {
                code: "messenger_refused",
            }
            .into())
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Me {
    pub user_id: i64,
    pub first_name: String,
    pub username: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Subscriptions {
    pub subscriptions: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
pub(super) struct Updates {
    pub updates: Vec<serde_json::Value>,
    pub marker: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct UploadUrl {
    pub url: String,
    pub token: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Video {
    urls: Option<VideoUrls>,
}

#[derive(Deserialize)]
struct VideoUrls {
    mp4_720: Option<String>,
    mp4_480: Option<String>,
    mp4_360: Option<String>,
    mp4_240: Option<String>,
    mp4_144: Option<String>,
    mp4_1080: Option<String>,
}

impl Video {
    /// 720p, then smaller ones: the largest often passes Macro's size limit.
    pub(super) fn address(&self) -> Option<&str> {
        let urls = self.urls.as_ref()?;
        [
            &urls.mp4_720,
            &urls.mp4_480,
            &urls.mp4_360,
            &urls.mp4_240,
            &urls.mp4_144,
            &urls.mp4_1080,
        ]
        .into_iter()
        .find_map(Option::as_deref)
    }
}

/// MAX's upload type. It refuses WebP as an image and OGG is not named among
/// its audio formats, so those go as files.
pub(super) fn upload_type(kind: MediaKind, mime: &str) -> &'static str {
    match (kind, mime) {
        (MediaKind::Image, "image/jpeg" | "image/png") => "image",
        (MediaKind::Video, _) => "video",
        (MediaKind::Audio, "audio/mpeg" | "audio/mp4") => "audio",
        _ => "file",
    }
}

fn at(milliseconds: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(milliseconds)
}

#[derive(Deserialize, Clone)]
pub(super) struct User {
    user_id: i64,
    #[serde(default)]
    first_name: String,
    last_name: Option<String>,
}

impl User {
    fn name(&self) -> Option<String> {
        let name = format!(
            "{} {}",
            self.first_name,
            self.last_name.as_deref().unwrap_or_default()
        );
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    fn person(&self) -> BotPerson {
        BotPerson {
            id: self.user_id.to_string(),
            name: self.name(),
        }
    }
}

/// `GET /chats/{id}`.
#[derive(Deserialize, Clone)]
pub(super) struct ChatInfo {
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    dialog_with_user: Option<User>,
}

#[derive(Deserialize)]
struct Recipient {
    chat_id: Option<i64>,
    #[serde(default)]
    chat_type: String,
}

#[derive(Deserialize)]
struct Link {
    #[serde(rename = "type")]
    kind: String,
    message: Option<Body>,
}

#[derive(Deserialize)]
struct Body {
    mid: String,
    text: Option<String>,
    attachments: Option<Vec<serde_json::Value>>,
}

#[derive(Deserialize)]
pub(super) struct Message {
    sender: Option<User>,
    recipient: Recipient,
    timestamp: i64,
    link: Option<Link>,
    body: Option<Body>,
}

/// A message MAX accepted.
#[derive(Deserialize)]
pub(super) struct Sent {
    message: Message,
}

impl Sent {
    pub(super) fn message(self) -> BotResult<SentMessage> {
        Ok(SentMessage {
            source_id: self.message.body.ok_or(BotError::Unclear)?.mid,
            sent_at: at(self.message.timestamp).ok_or(BotError::Unclear)?,
        })
    }
}

/// An attachment of a message; kinds without content are passed over.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Attachment {
    Image {
        payload: Address,
    },
    Video {
        payload: Address,
    },
    Audio {
        payload: Address,
    },
    File {
        payload: Address,
        #[serde(default)]
        filename: String,
        size: Option<u64>,
    },
    Sticker {
        payload: Address,
        width: Option<u32>,
        height: Option<u32>,
    },
    Contact {
        payload: Contact,
    },
    Location {
        latitude: f64,
        longitude: f64,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Address {
    url: Option<String>,
    token: Option<String>,
}

#[derive(Deserialize)]
struct Contact {
    max_info: Option<User>,
}

impl Body {
    fn content(self) -> (String, Vec<RemoteFile>) {
        let mut text = self.text.unwrap_or_default();
        let mut files = Vec::new();
        let mut line = |added: String| {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&added);
        };
        for attachment in self.attachments.unwrap_or_default() {
            // A kind added later must not hide the rest of the message.
            let Ok(attachment) = serde_json::from_value(attachment) else {
                continue;
            };
            let file = |locator: Option<String>, mime: &str, filename: &str| {
                locator.map(|locator| RemoteFile {
                    locator,
                    mime: mime.to_owned(),
                    filename: filename.to_owned(),
                    size: 0,
                    shape: MediaShape::default(),
                    presentation: None,
                })
            };
            files.extend(match attachment {
                Attachment::Image { payload } => file(payload.url, "image/jpeg", "photo.jpg"),
                Attachment::Video { payload } => file(
                    payload.token.map(|token| format!("{VIDEO}{token}")),
                    "video/mp4",
                    "video.mp4",
                ),
                Attachment::Audio { payload } => file(payload.url, "audio/mpeg", "audio.mp3"),
                Attachment::File {
                    payload,
                    filename,
                    size,
                } => file(payload.url, mime_of(&filename), &filename).map(|file| RemoteFile {
                    size: size.unwrap_or(0),
                    ..file
                }),
                Attachment::Sticker {
                    payload,
                    width,
                    height,
                } => file(payload.url, "image/webp", "sticker.webp").map(|file| RemoteFile {
                    shape: MediaShape {
                        width,
                        height,
                        duration_seconds: None,
                    },
                    presentation: Some(MediaPresentation::Sticker),
                    ..file
                }),
                Attachment::Contact { payload } => {
                    if let Some(name) = payload.max_info.as_ref().and_then(User::name) {
                        line(format!("👤 {name}"));
                    }
                    None
                }
                Attachment::Location {
                    latitude,
                    longitude,
                } => {
                    line(format!("📍 {latitude}, {longitude}"));
                    None
                }
                Attachment::Other => None,
            });
        }
        (text, files)
    }
}

/// One update.
#[derive(Deserialize)]
#[serde(tag = "update_type", rename_all = "snake_case")]
pub(super) enum Update {
    MessageCreated {
        message: Message,
    },
    MessageEdited {
        timestamp: i64,
        message: Message,
    },
    MessageRemoved {
        timestamp: i64,
        message_id: String,
        chat_id: i64,
    },
    BotAdded {
        timestamp: i64,
        chat_id: i64,
    },
    BotRemoved {
        chat_id: i64,
    },
    BotStarted {
        timestamp: i64,
        chat_id: i64,
    },
    BotStopped {
        chat_id: i64,
    },
    ChatTitleChanged {
        timestamp: i64,
        chat_id: i64,
    },
}

impl Update {
    /// The chat it happened in.
    pub(super) fn chat(&self) -> i64 {
        match self {
            Self::MessageCreated { message } | Self::MessageEdited { message, .. } => {
                message.recipient.chat_id.unwrap_or_default()
            }
            Self::MessageRemoved { chat_id, .. }
            | Self::BotAdded { chat_id, .. }
            | Self::BotRemoved { chat_id }
            | Self::BotStarted { chat_id, .. }
            | Self::BotStopped { chat_id }
            | Self::ChatTitleChanged { chat_id, .. } => *chat_id,
        }
    }

    /// A message this person or bot wrote.
    pub(super) fn is_by(&self, id: &str) -> bool {
        matches!(self, Self::MessageCreated { message }
            if message.sender.as_ref().is_some_and(|sender| sender.user_id.to_string() == id))
    }

    /// A name read before is out of date.
    pub(super) fn renames(&self) -> bool {
        matches!(self, Self::ChatTitleChanged { .. } | Self::BotAdded { .. })
    }

    /// The chat's name belongs to the events.
    pub(super) fn needs_chat(&self) -> bool {
        matches!(
            self,
            Self::MessageCreated { .. }
                | Self::BotAdded { .. }
                | Self::BotStarted { .. }
                | Self::ChatTitleChanged { .. }
        )
    }

    pub(super) fn events(self, info: Option<&ChatInfo>) -> Vec<BotEvent> {
        let chat = self.chat().to_string();
        match self {
            Self::MessageCreated { message } => message.written(chat, info),
            Self::MessageEdited { timestamp, message } => {
                let (Some(at), Some(body)) = (at(timestamp), message.body) else {
                    return vec![];
                };
                vec![BotEvent::Edited {
                    chat,
                    source_id: body.mid.clone(),
                    text: body.content().0,
                    at,
                }]
            }
            Self::MessageRemoved {
                timestamp,
                message_id,
                ..
            } => at(timestamp)
                .map(|at| BotEvent::Deleted {
                    chat,
                    source_id: message_id,
                    at,
                })
                .into_iter()
                .collect(),
            Self::BotAdded { timestamp, .. } | Self::ChatTitleChanged { timestamp, .. } => {
                seen(chat, "chat", None, info, timestamp)
                    .into_iter()
                    .collect()
            }
            Self::BotStarted { timestamp, .. } => seen(chat, "dialog", None, info, timestamp)
                .into_iter()
                .collect(),
            Self::BotRemoved { .. } | Self::BotStopped { .. } => vec![BotEvent::Left { chat }],
        }
    }
}

fn seen(
    id: String,
    kind: &str,
    sender: Option<&User>,
    info: Option<&ChatInfo>,
    timestamp: i64,
) -> Option<BotEvent> {
    let kind = info.map_or(kind, |info| info.kind.as_str());
    let title = info
        .and_then(|info| {
            info.title
                .clone()
                .or_else(|| info.dialog_with_user.as_ref().and_then(User::name))
        })
        .or_else(|| sender.filter(|_| kind == "dialog").and_then(User::name))
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| id.clone());
    Some(BotEvent::Chat {
        kind: if kind == "dialog" {
            ExternalChatKind::Direct
        } else {
            ExternalChatKind::Group
        },
        id,
        title,
        can_post: None,
        at: at(timestamp)?,
    })
}

impl Message {
    fn written(self, chat: String, info: Option<&ChatInfo>) -> Vec<BotEvent> {
        let Some(seen) = seen(
            chat.clone(),
            &self.recipient.chat_type,
            self.sender.as_ref(),
            info,
            self.timestamp,
        ) else {
            return vec![];
        };
        let (Some(sent_at), Some(body)) = (at(self.timestamp), self.body) else {
            return vec![seen];
        };
        // A post of a channel has no sender but the channel.
        let sender = self.sender.as_ref().map_or_else(
            || BotPerson {
                id: chat.clone(),
                name: info.and_then(|info| info.title.clone()),
            },
            User::person,
        );
        let source_id = body.mid.clone();
        let (mut text, mut files) = body.content();
        let (mut reply_to, mut forwarded) = (None, false);
        if let Some(link) = self.link {
            match (link.kind.as_str(), link.message) {
                ("reply", Some(message)) => reply_to = Some(message.mid),
                ("forward", message) => {
                    forwarded = true;
                    if let Some((linked, attached)) = message.map(Body::content) {
                        if !text.is_empty() && !linked.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(&linked);
                        files.extend(attached);
                    }
                }
                _ => {}
            }
        }
        if text.is_empty() && files.is_empty() {
            return vec![seen];
        }
        vec![
            seen,
            BotEvent::Message(BotMessage {
                chat,
                source_id,
                sender,
                text,
                sent_at,
                reply_to,
                forwarded,
                files,
            }),
        ]
    }
}
