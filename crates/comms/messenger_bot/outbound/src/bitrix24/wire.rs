//! The parts of Bitrix24's objects Macro reads.

use chrono::{DateTime, Utc};
use external_chat_core::models::{ExternalChatKind, MediaShape};
use messenger_bot_core::bot::{
    BotError, BotEvent, BotMessage, BotPerson, BotResult, RemoteFile, UNKNOWN_MIME,
};
use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
pub(super) struct Answer<T> {
    pub result: T,
}

/// The body of a refused request; its description is never kept.
#[derive(Deserialize, Default)]
pub(super) struct Refusal {
    #[serde(default)]
    error: String,
}

impl Refusal {
    pub(super) fn meaning(&self, status: u16) -> BotError {
        match (status, self.error.as_str()) {
            (_, "QUERY_LIMIT_EXCEEDED") => BotError::RateLimited {
                retry_after: Duration::from_secs(2),
            },
            // The method is blocked for five minutes.
            (429, _) | (_, "OPERATION_TIME_LIMIT") => BotError::RateLimited {
                retry_after: Duration::from_secs(300),
            },
            (500.., _) => BotError::Unclear,
            (401, _)
            | (
                _,
                "NO_AUTH_FOUND"
                | "INVALID_CREDENTIALS"
                | "expired_token"
                | "insufficient_scope"
                | "PORTAL_DELETED"
                | "BOT_NOT_FOUND"
                | "BOT_OWNERSHIP_ERROR",
            ) => BotError::Unauthorized,
            (_, "ACCESS_DENIED") => BotError::Rejected {
                code: "bot_not_allowed",
            },
            (_, "FILE_TOO_LARGE") => BotError::Rejected {
                code: "file_too_large",
            },
            (_, "STORAGE_QUOTA_EXCEEDED" | "FILE_INVALID_CONTENT" | "FILE_UPLOAD_FAILED") => {
                BotError::Rejected {
                    code: "file_refused",
                }
            }
            _ => BotError::Rejected {
                code: "messenger_refused",
            },
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Done {
    result: bool,
}

impl Done {
    pub(super) fn done(self) -> BotResult<()> {
        if self.result {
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
pub(super) struct Registered {
    pub bot: Bot,
}

#[derive(Deserialize)]
pub(super) struct Bot {
    pub id: i64,
    #[serde(default, rename = "type")]
    pub kind: String,
}

#[derive(Deserialize)]
pub(super) struct Sent {
    pub id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Uploaded {
    pub message_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FileLink {
    pub download_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Events {
    events: Vec<serde_json::Value>,
    pub next_offset: i64,
}

#[derive(Deserialize)]
struct Event {
    date: Option<DateTime<Utc>>,
    #[serde(flatten)]
    happened: Happened,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "data")]
enum Happened {
    #[serde(rename = "ONIMBOTV2MESSAGEADD")]
    Added(Written),
    #[serde(rename = "ONIMBOTV2MESSAGEUPDATE")]
    Updated(Written),
    #[serde(rename = "ONIMBOTV2MESSAGEDELETE")]
    Deleted(Removed),
    #[serde(rename = "ONIMBOTV2JOINCHAT")]
    Joined(Joined),
}

#[derive(Deserialize)]
struct Written {
    message: Message,
    chat: Chat,
    user: Option<User>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Removed {
    message_id: i64,
    chat: Chat,
}

#[derive(Deserialize)]
struct Joined {
    chat: Chat,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    dialog_id: String,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct User {
    id: i64,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: i64,
    author_id: i64,
    date: Option<DateTime<Utc>>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    is_system: bool,
    forward: Option<serde::de::IgnoredAny>,
    /// An object, or an empty array.
    #[serde(default)]
    params: serde_json::Value,
}

/// An id that some answers carry as text.
fn id(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(id) if !id.is_empty() => Some(id.clone()),
        serde_json::Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

impl Message {
    fn files(&self) -> Vec<RemoteFile> {
        self.params["FILE_ID"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(id)
            .map(|locator| RemoteFile {
                locator,
                // The event says nothing else about the file.
                mime: UNKNOWN_MIME.to_owned(),
                filename: "file".to_owned(),
                size: 0,
                shape: MediaShape::default(),
                presentation: None,
            })
            .collect()
    }
}

/// The text without Bitrix24's formatting: a tag's content stays, a line
/// break becomes one, and a named link keeps its address.
fn plain(text: &str) -> String {
    const TAGS: [&str; 16] = [
        "b", "i", "u", "s", "size", "color", "url", "user", "chat", "context", "code", "put",
        "send", "call", "img", "icon",
    ];
    let (mut plain, mut rest) = (String::with_capacity(text.len()), text);
    let mut links = Vec::new();
    while let Some(start) = rest.find('[') {
        plain.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find(']') else { break };
        let tag = &rest[1..end];
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(['=', ' '])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name == "br" {
            plain.push('\n');
        } else if TAGS.contains(&name.as_str()) {
            match (name.as_str(), closing) {
                ("user", false) => plain.push('@'),
                ("url", false) => links.push(tag.split_once('=').map(|(_, address)| address)),
                ("url", true) => {
                    if let Some(Some(address)) = links.pop()
                        && !plain.ends_with(address)
                    {
                        plain.push_str(&format!(" ({address})"));
                    }
                }
                _ => {}
            }
        } else {
            // Square brackets someone typed.
            plain.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    plain.push_str(rest);
    plain
}

impl Chat {
    fn seen(&self, user: Option<&User>, at: DateTime<Utc>) -> BotEvent {
        let direct = self.kind == "private" || !self.dialog_id.starts_with("chat");
        let person = user.filter(|_| direct).map(|user| user.name.as_str());
        BotEvent::Chat {
            id: self.dialog_id.clone(),
            kind: if direct {
                ExternalChatKind::Direct
            } else {
                ExternalChatKind::Group
            },
            title: person
                .into_iter()
                .chain([self.name.as_str(), self.dialog_id.as_str()])
                .find(|title| !title.trim().is_empty())
                .unwrap_or_default()
                .to_owned(),
            can_post: None,
            at,
        }
    }
}

impl Events {
    /// Events of another kind or shape are passed over.
    pub(super) fn events(self, bot_id: i64) -> Vec<BotEvent> {
        self.events
            .into_iter()
            .filter_map(|event| serde_json::from_value::<Event>(event).ok())
            .flat_map(|event| event.events(bot_id))
            .collect()
    }
}

impl Event {
    fn events(self, bot_id: i64) -> Vec<BotEvent> {
        let at = self.date.unwrap_or_else(Utc::now);
        match self.happened {
            Happened::Joined(joined) => vec![joined.chat.seen(None, at)],
            Happened::Deleted(removed) => vec![BotEvent::Deleted {
                chat: removed.chat.dialog_id,
                source_id: removed.message_id.to_string(),
                at,
            }],
            Happened::Updated(written) => vec![BotEvent::Edited {
                chat: written.chat.dialog_id,
                source_id: written.message.id.to_string(),
                text: plain(&written.message.text),
                at,
            }],
            Happened::Added(written) => written.events(bot_id, at),
        }
    }
}

impl Written {
    fn events(self, bot_id: i64, at: DateTime<Utc>) -> Vec<BotEvent> {
        let message = self.message;
        // The bot's own messages are stored when they are sent.
        if message.author_id == bot_id {
            return vec![];
        }
        let seen = self.chat.seen(self.user.as_ref(), at);
        let (text, files) = (plain(&message.text), message.files());
        if message.is_system || message.author_id == 0 || (text.is_empty() && files.is_empty()) {
            return vec![seen];
        }
        vec![
            seen,
            BotEvent::Message(BotMessage {
                chat: self.chat.dialog_id,
                source_id: message.id.to_string(),
                sender: BotPerson {
                    id: message.author_id.to_string(),
                    name: self
                        .user
                        .filter(|user| user.id == message.author_id)
                        .map(|user| user.name)
                        .filter(|name| !name.is_empty()),
                },
                text,
                sent_at: message.date.unwrap_or(at),
                reply_to: id(&message.params["REPLY_ID"]).filter(|id| id != "0"),
                forwarded: message.forward.is_some(),
                files,
            }),
        ]
    }
}

#[cfg(test)]
mod test {
    use super::plain;

    #[test]
    fn formatting_is_removed_and_typed_brackets_stay() {
        assert_eq!(
            plain(
                "[USER=5]Ann[/USER], [b]see[/b][br][url=https://example.com/a]the plan[/url] [1] a[0]"
            ),
            "@Ann, see\nthe plan (https://example.com/a) [1] a[0]"
        );
        assert_eq!(
            plain("[url]https://example.com[/url] ["),
            "https://example.com ["
        );
    }
}
