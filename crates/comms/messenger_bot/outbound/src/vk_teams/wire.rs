//! The parts of VK Teams' objects Macro reads.

use crate::media::mime_of;
use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, MediaPresentation, MediaShape};
use messenger_bot_core::bot::{
    AddedChat, BotError, BotEvent, BotMessage, BotPerson, BotResult, RemoteFile, UNKNOWN_MIME,
};
use serde::Deserialize;
use std::collections::HashMap;

/// Every answer, with status 200 also when the request was refused.
#[derive(Deserialize)]
pub(super) struct Answer<T> {
    /// Missing in answers of some versions of `events/get` and `files/getInfo`.
    ok: Option<bool>,
    description: Option<String>,
    #[serde(flatten)]
    result: Option<T>,
}

impl<T> Answer<T> {
    /// The answer's description is compared and never kept.
    pub(super) fn result(self) -> BotResult<T> {
        if self.ok == Some(false) {
            return Err(match self.description.as_deref() {
                Some("Invalid token") => BotError::Unauthorized,
                _ => BotError::Rejected {
                    code: "messenger_refused",
                },
            }
            .into());
        }
        self.result.ok_or_else(|| BotError::Unclear.into())
    }
}

/// An answer without content.
#[derive(Deserialize)]
pub(super) struct Done {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Me {
    pub user_id: String,
    pub first_name: String,
    pub nick: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sent {
    pub msg_id: String,
}

#[derive(Deserialize)]
pub(super) struct FileInfo {
    pub url: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
pub(super) struct Events {
    events: Vec<RawEvent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEvent {
    event_id: i64,
    #[serde(flatten)]
    event: serde_json::Value,
}

impl Events {
    pub(super) fn last_id(&self) -> Option<i64> {
        self.events.iter().map(|event| event.event_id).max()
    }

    /// The events Macro reads; one of another kind or shape is passed over.
    pub(super) fn known(self) -> impl Iterator<Item = Event> {
        self.events
            .into_iter()
            .filter_map(|event| serde_json::from_value(event.event).ok())
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub(super) enum Event {
    NewMessage(Message),
    EditedMessage(Edited),
    DeletedMessage(Deleted),
    NewChatMembers(Joined),
    LeftChatMembers(Left),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    chat_id: String,
    #[serde(default, rename = "type")]
    kind: String,
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contact {
    user_id: String,
    first_name: Option<String>,
    last_name: Option<String>,
}

impl Contact {
    fn name(&self) -> Option<String> {
        let name = [&self.first_name, &self.last_name]
            .into_iter()
            .flatten()
            .map(|part| part.trim())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        (!name.is_empty()).then_some(name)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    msg_id: String,
    chat: Chat,
    from: Contact,
    timestamp: i64,
    #[serde(default)]
    text: String,
    #[serde(default)]
    parts: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Edited {
    msg_id: String,
    chat: Chat,
    timestamp: i64,
    edited_timestamp: Option<i64>,
    text: Option<String>,
    #[serde(default)]
    parts: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Deleted {
    msg_id: String,
    chat: Chat,
    timestamp: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Joined {
    chat: Chat,
    /// Not in every version of the event.
    timestamp: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Left {
    chat: Chat,
    left_members: Vec<Contact>,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
enum MessagePart {
    Sticker(FilePart),
    Voice(FilePart),
    File(FilePart),
    Mention(Contact),
    Reply(Linked),
    Forward(Linked),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FilePart {
    file_id: String,
    caption: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Linked {
    message: LinkedMessage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LinkedMessage {
    msg_id: String,
    #[serde(default)]
    text: String,
}

fn at(seconds: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(seconds, 0)
}

/// A kind of part added later must not hide the rest of the message.
fn known(parts: Vec<serde_json::Value>) -> Vec<MessagePart> {
    parts
        .into_iter()
        .filter_map(|part| serde_json::from_value(part).ok())
        .collect()
}

/// Write the names of mentioned people in place of `@[id]`.
fn with_names(mut text: String, parts: &[MessagePart]) -> String {
    for part in parts {
        if let MessagePart::Mention(person) = part
            && let Some(name) = person.name()
        {
            text = text.replace(&format!("@[{}]", person.user_id), &format!("@{name}"));
        }
    }
    text
}

impl Chat {
    fn seen(&self, sender: Option<&Contact>, at: DateTime<Utc>) -> BotEvent {
        let direct = self.kind == "private";
        BotEvent::Chat {
            id: self.chat_id.clone(),
            kind: if direct {
                ExternalChatKind::Direct
            } else {
                ExternalChatKind::Group
            },
            title: self
                .title
                .clone()
                .or_else(|| sender.filter(|_| direct).and_then(Contact::name))
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| self.chat_id.clone()),
            can_post: None,
            at,
        }
    }
}

impl FilePart {
    fn remote(
        self,
        info: Option<&FileInfo>,
        mime: &str,
        presentation: Option<MediaPresentation>,
    ) -> RemoteFile {
        let filename = info.map_or("", |info| info.filename.as_str());
        let named = mime_of(filename);
        let known_name = named != "application/octet-stream";
        let mime = match self.kind.as_deref() {
            _ if known_name => named,
            Some("image") => "image/jpeg",
            Some("video") => "video/mp4",
            Some("audio") => "audio/mpeg",
            _ => mime,
        };
        RemoteFile {
            mime: mime.to_owned(),
            filename: if filename.is_empty() {
                "file".to_owned()
            } else {
                filename.to_owned()
            },
            size: info.map_or(0, |info| info.size),
            shape: MediaShape::default(),
            presentation,
            locator: self.file_id,
        }
    }
}

impl Event {
    /// The files of added chats, whose names have to be asked for.
    pub(super) fn file_ids(&self, added: &[AddedChat]) -> Vec<&str> {
        let Self::NewMessage(message) = self else {
            return vec![];
        };
        if !added.iter().any(|chat| chat.id == message.chat.chat_id) {
            return vec![];
        }
        message
            .parts
            .iter()
            .filter(|part| matches!(part["type"].as_str(), Some("file" | "voice" | "sticker")))
            .filter_map(|part| part["payload"]["fileId"].as_str())
            .collect()
    }

    pub(super) fn events(self, bot_id: &str, files: &HashMap<String, FileInfo>) -> Vec<BotEvent> {
        match self {
            Self::NewMessage(message) => message.events(files),
            Self::EditedMessage(edited) => {
                let when = at(edited.edited_timestamp.unwrap_or(edited.timestamp));
                let (Some(at), Some(text)) = (when, edited.text) else {
                    return vec![];
                };
                vec![BotEvent::Edited {
                    chat: edited.chat.chat_id,
                    source_id: edited.msg_id,
                    text: with_names(text, &known(edited.parts)),
                    at,
                }]
            }
            Self::DeletedMessage(deleted) => at(deleted.timestamp)
                .map(|at| BotEvent::Deleted {
                    chat: deleted.chat.chat_id,
                    source_id: deleted.msg_id,
                    at,
                })
                .into_iter()
                .collect(),
            Self::NewChatMembers(joined) => {
                let at = joined.timestamp.and_then(at).unwrap_or_else(Utc::now);
                vec![joined.chat.seen(None, at)]
            }
            Self::LeftChatMembers(left) => {
                if left
                    .left_members
                    .iter()
                    .any(|member| member.user_id == bot_id)
                {
                    vec![BotEvent::Left {
                        chat: left.chat.chat_id,
                    }]
                } else {
                    vec![]
                }
            }
        }
    }
}

impl Message {
    fn events(self, infos: &HashMap<String, FileInfo>) -> Vec<BotEvent> {
        let Some(sent_at) = at(self.timestamp) else {
            return vec![];
        };
        let seen = self.chat.seen(Some(&self.from), sent_at);
        let parts = known(self.parts);
        let mut text = with_names(self.text, &parts);
        let (mut files, mut captions) = (Vec::new(), Vec::new());
        let (mut reply_to, mut forwarded) = (None, false);
        for part in parts {
            let (file, mime, presentation) = match part {
                MessagePart::Sticker(file) => {
                    (file, "image/webp", Some(MediaPresentation::Sticker))
                }
                MessagePart::Voice(file) => (file, "audio/aac", Some(MediaPresentation::VoiceNote)),
                // Without its name the type is read from the downloaded bytes.
                MessagePart::File(file) if !infos.contains_key(&file.file_id) => {
                    (file, UNKNOWN_MIME, None)
                }
                MessagePart::File(file) => (file, "application/octet-stream", None),
                MessagePart::Mention(_) => continue,
                MessagePart::Reply(reply) => {
                    reply_to = Some(reply.message.msg_id);
                    continue;
                }
                MessagePart::Forward(forward) => {
                    forwarded = true;
                    captions.push(forward.message.text);
                    continue;
                }
            };
            // A message with a file may carry the file's address as its text.
            if text.contains(&file.file_id) {
                text.clear();
            }
            captions.extend(file.caption.clone());
            let info = infos.get(&file.file_id);
            files.push(file.remote(info, mime, presentation));
        }
        for caption in captions {
            if caption.is_empty() || caption == text {
                continue;
            }
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&caption);
        }
        if text.is_empty() && files.is_empty() {
            return vec![seen];
        }
        vec![
            seen,
            BotEvent::Message(BotMessage {
                chat: self.chat.chat_id,
                source_id: self.msg_id,
                sender: BotPerson {
                    name: self.from.name(),
                    id: self.from.user_id,
                },
                text,
                sent_at,
                reply_to,
                forwarded,
                files,
            }),
        ]
    }
}
