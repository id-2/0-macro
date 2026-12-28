//! Lark's messaging API, <https://open.larksuite.com/document/server-docs/im-v1>.
//!
//! The person creates a custom app with a bot in their Lark and enters its id
//! and secret. Lark sends events only to an address on the internet or over
//! its own connection, so Macro reads the added groups instead, message list
//! by message list. That shows new messages, not later edits or deletions.
//! Direct chats are not listed, and Lark refuses this in external groups.

mod token;
mod wire;

use crate::http;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use external_chat_core::models::{Capabilities, ExternalChatProvider, MediaKind, Mutation};
use messenger_bot_core::bot::{
    AddedChat, Batch, BotConnection, BotDescriptor, BotError, BotEvent, BotIdentity, BotMessenger,
    BotResult, ConnectField, ConnectFields, OutgoingFile, PollRequest, SentMessage,
};
use reqwest::{
    Client, RequestBuilder,
    multipart::{Form, Part},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use service_urls::LarkApiUrl;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Mutex,
    time::{Duration, Instant},
};
use token::{Credentials, Tokens};
use uuid::Uuid;
use wire::{Answer, Bot, Chats, FileKey, ImageKey, Members, Messages, Nothing, Sent};

#[cfg(test)]
mod test;

/// Macro's own limit: Lark's is 150 KB of JSON, where a character takes up to
/// six bytes.
const TEXT_LIMIT: u32 = 20_000;
/// Larger images are sent as files.
const IMAGE_LIMIT_BYTES: usize = 10 * 1024 * 1024;
/// Largest file Lark accepts.
const FILE_LIMIT_BYTES: usize = 30 * 1024 * 1024;
const APP_ID: &str = "app_id";
const APP_SECRET: &str = "app_secret";
/// How often the list of groups is read.
const CHATS_EVERY: Duration = Duration::from_secs(60);
/// How long the names of a group's members are used, and how soon an unknown
/// one is looked up again.
const NAMES_TTL: Duration = Duration::from_secs(600);
const NAMES_RETRY: Duration = Duration::from_secs(60);
/// Between two groups: an app may make 1000 requests a minute.
const PACE: Duration = Duration::from_millis(100);
/// Pages of messages read of one group before the next one has its turn.
const PAGES: usize = 10;
/// A poll starts no further group after this long; the next one goes on there.
const BUDGET: Duration = Duration::from_secs(20);
/// Groups named to the add list, as many as it keeps.
const CHAT_LIST: usize = 1_000;
/// While the last message is this new, the list is read again from a little
/// before it: Lark may list messages out of order. Storing skips known ones.
const FRESH: Duration = Duration::from_secs(60);
const OVERLAP_MS: i64 = 5_000;
/// Groups whose names are kept in memory.
const NAMES: usize = 2_000;

/// The adapter.
pub struct LarkMessenger {
    client: Client,
    base_url: String,
    tokens: Tokens,
    /// When an account's groups were last listed.
    listed: Mutex<HashMap<Uuid, Instant>>,
    names: Mutex<HashMap<(Uuid, String), Names>>,
}

/// The members of a group by id.
#[derive(Clone)]
struct Names {
    read: Instant,
    names: HashMap<String, String>,
}

/// A request's name in traces, and the request without its token.
type Request = (&'static str, RequestBuilder);

impl LarkMessenger {
    /// Talk to Lark at `base_url`.
    pub fn new(client: Client, base_url: &LarkApiUrl) -> Self {
        Self::at(client, base_url.as_str())
    }

    fn at(client: Client, base_url: &str) -> Self {
        let base_url = base_url.trim_end_matches('/').to_owned();
        Self {
            tokens: Tokens::new(client.clone(), base_url.clone()),
            client,
            base_url,
            listed: Mutex::default(),
            names: Mutex::default(),
        }
    }

    /// The address of a path made of `segments`, each escaped.
    fn url(&self, segments: &[&str]) -> BotResult<url::Url> {
        const BROKEN: BotError = BotError::Invalid("the Lark address is not a URL");
        let mut url = url::Url::parse(&self.base_url).map_err(|_| BROKEN)?;
        url.path_segments_mut()
            .map_err(|()| BROKEN)?
            .pop_if_empty()
            .push("open-apis")
            .extend(segments);
        Ok(url)
    }

    fn message_url(&self, id: &str) -> BotResult<url::Url> {
        self.url(&["im", "v1", "messages", id])
    }

    /// Send a request with the app's token, in its own span.
    #[tracing::instrument(name = "lark.request", skip_all, fields(operation, outcome))]
    async fn call<T: DeserializeOwned>(
        &self,
        credentials: &Credentials,
        (operation, request): Request,
    ) -> BotResult<T> {
        let span = tracing::Span::current();
        span.record("operation", operation);
        let result = async {
            let token = self.tokens.get(credentials).await?;
            let response = http::send(request.bearer_auth(token.expose())).await?;
            let status = response.status().as_u16();
            if status >= 500 {
                return Err(BotError::Unclear.into());
            }
            let answer: Answer<T> = http::json(response).await?;
            if answer.token_expired() {
                self.tokens.forget(credentials);
            }
            answer.result(status)
        }
        .await;
        span.record(
            "outcome",
            match &result {
                Ok(_) => "ok",
                Err(error) => error.current_context().code(),
            },
        );
        result
    }

    /// The groups the bot is in, and those it left; nothing when they were
    /// read a moment ago.
    async fn chats(
        &self,
        account: Uuid,
        credentials: &Credentials,
        added: &[AddedChat],
    ) -> BotResult<Vec<BotEvent>> {
        let fresh = |listed: &Instant| listed.elapsed() < CHATS_EVERY;
        if self
            .listed
            .lock()
            .is_ok_and(|listed| listed.get(&account).is_some_and(fresh))
        {
            return Ok(vec![]);
        }
        let url = self.url(&["im", "v1", "chats"])?;
        let wanted: HashSet<&str> = added.iter().map(|chat| chat.id.as_str()).collect();
        let (mut events, mut present, mut others) = (Vec::new(), HashSet::new(), 0usize);
        let mut page = None;
        loop {
            let request = self
                .client
                .get(url.clone())
                .query(&[("page_size", "100")])
                .query(&page.map(|token: String| [("page_token", token)]));
            let read: Chats = self.call(credentials, ("chats", request)).await?;
            page = read.next_page();
            for chat in read.usable() {
                if wanted.contains(chat.chat_id.as_str()) {
                    present.insert(chat.chat_id.clone());
                } else if others < CHAT_LIST {
                    others += 1;
                } else {
                    continue;
                }
                events.push(chat.seen(Utc::now()));
            }
            if page.is_none() {
                break;
            }
        }
        events.extend(
            added
                .iter()
                .filter(|chat| !present.contains(&chat.id))
                .map(|chat| BotEvent::Left {
                    chat: chat.id.clone(),
                }),
        );
        if let Ok(mut listed) = self.listed.lock() {
            listed.insert(account, Instant::now());
        }
        Ok(events)
    }

    /// The names of a group's members. Lark shows them only with the
    /// permission to; messages arrive without names otherwise.
    async fn names(
        &self,
        account: Uuid,
        credentials: &Credentials,
        chat: &str,
        wanted: &HashSet<String>,
    ) -> HashMap<String, String> {
        let key = (account, chat.to_owned());
        let known = self
            .names
            .lock()
            .ok()
            .and_then(|names| names.get(&key).cloned());
        if let Some(known) = known {
            let complete = wanted.iter().all(|id| known.names.contains_key(id));
            let ttl = if complete { NAMES_TTL } else { NAMES_RETRY };
            if known.read.elapsed() < ttl {
                return known.names;
            }
        }
        let names = match self.members(credentials, chat).await {
            Ok(names) => names,
            Err(error) => {
                let code = error.current_context().code();
                tracing::warn!(code, "Lark did not name the members of a group");
                HashMap::new()
            }
        };
        if let Ok(mut all) = self.names.lock() {
            if all.len() >= NAMES {
                all.clear();
            }
            all.insert(
                key,
                Names {
                    read: Instant::now(),
                    names: names.clone(),
                },
            );
        }
        names
    }

    async fn members(
        &self,
        credentials: &Credentials,
        chat: &str,
    ) -> BotResult<HashMap<String, String>> {
        let url = self.url(&["im", "v1", "chats", chat, "members"])?;
        let mut names = HashMap::new();
        let mut page = None;
        for _ in 0..PAGES {
            let request = self
                .client
                .get(url.clone())
                .query(&[("page_size", "100")])
                .query(&page.map(|token: String| [("page_token", token)]));
            let read: Members = self.call(credentials, ("members", request)).await?;
            page = read.next_page();
            names.extend(read.names());
            if page.is_none() {
                break;
            }
        }
        Ok(names)
    }

    /// The messages of one group after `last` milliseconds, and the time of
    /// the latest one.
    async fn read_chat(
        &self,
        account: Uuid,
        credentials: &Credentials,
        chat: &str,
        last: i64,
    ) -> BotResult<(Vec<BotEvent>, i64)> {
        let url = self.url(&["im", "v1", "messages"])?;
        let fresh = Utc::now().timestamp_millis() - last < FRESH.as_millis() as i64;
        let after = if fresh { last - OVERLAP_MS } else { last };
        let since = (after / 1000).to_string();
        let (mut items, mut latest) = (Vec::new(), last);
        let mut page = None;
        for _ in 0..PAGES {
            let request = self
                .client
                .get(url.clone())
                .query(&[
                    ("container_id_type", "chat"),
                    ("container_id", chat),
                    ("start_time", &since),
                    ("sort_type", "ByCreateTimeAsc"),
                    ("page_size", "50"),
                ])
                .query(&page.map(|token: String| [("page_token", token)]));
            let read: Messages = self.call(credentials, ("messages", request)).await?;
            page = read.next_page();
            for item in read.after(after) {
                latest = latest.max(item.created());
                items.push(item);
            }
            if page.is_none() {
                break;
            }
        }
        let senders: HashSet<String> = items.iter().filter_map(wire::Item::person).collect();
        let names = if senders.is_empty() {
            HashMap::new()
        } else {
            self.names(account, credentials, chat, &senders).await
        };
        let events = items
            .into_iter()
            .filter_map(|item| item.message(chat, &credentials.app_id, &names))
            .map(BotEvent::Message)
            .collect();
        Ok((events, latest))
    }

    /// Upload a file; returns its message type and content.
    async fn upload(
        &self,
        credentials: &Credentials,
        file: OutgoingFile,
    ) -> BotResult<(&'static str, serde_json::Value)> {
        let as_image = file.kind == MediaKind::Image && file.bytes.len() <= IMAGE_LIMIT_BYTES;
        if file.bytes.len() > FILE_LIMIT_BYTES {
            return Err(BotError::Rejected {
                code: "file_too_large",
            }
            .into());
        }
        let part = Part::bytes(file.bytes)
            .file_name(file.filename.clone())
            .mime_str(&file.mime)
            .map_err(|_| BotError::Invalid("the file has no valid type"))?;
        let post = |url, form| {
            self.client
                .post(url)
                .multipart(form)
                .timeout(http::TRANSFER_TIMEOUT)
        };
        if as_image {
            let form = Form::new()
                .text("image_type", "message")
                .part("image", part);
            let request = post(self.url(&["im", "v1", "images"])?, form);
            let key: ImageKey = self.call(credentials, ("upload_image", request)).await?;
            return Ok(("image", json!({ "image_key": key.image_key })));
        }
        let (file_type, message_type) = match file.mime.as_str() {
            "video/mp4" => ("mp4", "media"),
            "application/pdf" => ("pdf", "file"),
            _ => ("stream", "file"),
        };
        let form = Form::new()
            .text("file_type", file_type)
            .text("file_name", file.filename)
            .part("file", part);
        let request = post(self.url(&["im", "v1", "files"])?, form);
        let key: FileKey = self.call(credentials, ("upload_file", request)).await?;
        Ok((message_type, json!({ "file_key": key.file_key })))
    }

    async fn post(
        &self,
        credentials: &Credentials,
        chat: &str,
        (message_type, content): (&str, serde_json::Value),
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let mut body = json!({ "msg_type": message_type, "content": content.to_string() });
        let request = match reply_to {
            Some(id) => self
                .client
                .post(self.url(&["im", "v1", "messages", id, "reply"])?),
            None => {
                body["receive_id"] = chat.into();
                self.client
                    .post(self.url(&["im", "v1", "messages"])?)
                    .query(&[("receive_id_type", "chat_id")])
            }
        };
        self.call::<Sent>(credentials, ("send", request.json(&body)))
            .await?
            .message()
    }
}

/// Where reading goes on.
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Cursor {
    /// Where each added group was read up to, in milliseconds.
    read: BTreeMap<String, i64>,
    /// The group whose turn is next, when a poll did not get to every one.
    next: Option<String>,
}

#[async_trait]
impl BotMessenger for LarkMessenger {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::Lark,
            fields: vec![
                ConnectField {
                    name: APP_ID,
                    secret: false,
                },
                ConnectField {
                    name: APP_SECRET,
                    secret: true,
                },
            ],
            capabilities: Capabilities {
                text_limit_chars: Some(TEXT_LIMIT),
                // A file is a message of its own, without a text.
                caption_limit_chars: Some(0),
                attachment_limit_bytes: FILE_LIMIT_BYTES as u32,
                mutations: vec![Mutation::Edit, Mutation::Delete],
                ..Capabilities::default()
            },
            lists_chats: true,
            reports_edits: false,
            reports_deletions: false,
        }
    }

    async fn identify(&self, fields: &ConnectFields) -> BotResult<BotIdentity> {
        let credentials = Credentials {
            app_id: fields.require(APP_ID)?.to_owned(),
            app_secret: fields.require(APP_SECRET)?.to_owned(),
        };
        let request = self.client.get(self.url(&["bot", "v3", "info"])?);
        let bot: Bot = self.call(&credentials, ("bot", request)).await?;
        if !bot.is_active() {
            return Err(BotError::Rejected {
                code: "bot_not_active",
            }
            .into());
        }
        Ok(BotIdentity {
            base_url: self.base_url.clone(),
            id: credentials.app_id.clone(),
            name: bot.name(),
            username: None,
            reads_all_messages: None,
            secret: credentials.seal()?,
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        let credentials = Credentials::open(&bot.secret)?;
        let mut events = self
            .chats(bot.account_id, &credentials, request.added)
            .await?;
        let before: Cursor = request
            .cursor
            .and_then(|cursor| serde_json::from_str(cursor).ok())
            .unwrap_or_default();
        // A group is read from the moment it was added, by Macro's clock; storing
        // drops what is older.
        let mut after = Cursor {
            read: request
                .added
                .iter()
                .map(|chat| {
                    let last = before.read.get(&chat.id).copied();
                    let since = chat.since.timestamp_millis() - OVERLAP_MS;
                    (chat.id.clone(), last.unwrap_or(since))
                })
                .collect(),
            next: None,
        };
        let first = before
            .next
            .as_ref()
            .and_then(|next| request.added.iter().position(|chat| chat.id == *next))
            .unwrap_or(0);
        let (earlier, later) = request.added.split_at(first);
        let started = Instant::now();
        let (mut refused, mut read) = (None, 0usize);
        for (index, AddedChat { id: chat, .. }) in later.iter().chain(earlier).enumerate() {
            if index > 0 {
                if started.elapsed() >= BUDGET {
                    after.next = Some(chat.clone());
                    break;
                }
                tokio::time::sleep(PACE).await;
            }
            let last = after.read.get(chat).copied().unwrap_or_default();
            match self
                .read_chat(bot.account_id, &credentials, chat, last)
                .await
            {
                Ok((messages, latest)) => {
                    read += 1;
                    events.extend(messages);
                    after.read.insert(chat.clone(), latest);
                }
                // One group's refusal or strange answer does not hold up the
                // others; it is read again in the next round.
                Err(error)
                    if matches!(
                        error.current_context(),
                        BotError::Rejected { .. } | BotError::Unclear
                    ) =>
                {
                    refused = Some(error);
                }
                // What was read is kept, and reading goes on from here.
                Err(error) if read > 0 && *error.current_context() != BotError::Unauthorized => {
                    after.next = Some(chat.clone());
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        if let Some(error) = refused.filter(|_| read == 0 && events.is_empty()) {
            return Err(error);
        }
        Ok(Batch {
            events,
            next_cursor: (after != before)
                .then(|| serde_json::to_string(&after).ok())
                .flatten(),
        })
    }

    async fn send_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let content = ("text", json!({ "text": text }));
        self.post(&Credentials::open(&bot.secret)?, chat, content, reply_to)
            .await
    }

    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        if file.caption.is_some() {
            return Err(BotError::Rejected {
                code: "caption_unsupported",
            }
            .into());
        }
        let credentials = Credentials::open(&bot.secret)?;
        // Nothing is posted before this succeeds, so a failure is repeatable.
        let content = self
            .upload(&credentials, file)
            .await
            .map_err(http::nothing_posted)?;
        self.post(&credentials, chat, content, reply_to).await
    }

    async fn edit_text(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        let request = self
            .client
            .put(self.message_url(source_id)?)
            .json(&json!({ "msg_type": "text", "content": json!({ "text": text }).to_string() }));
        self.call::<Nothing>(&Credentials::open(&bot.secret)?, ("edit", request))
            .await
            .map(|_| ())
    }

    async fn delete_message(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        let request = self.client.delete(self.message_url(source_id)?);
        self.call::<Nothing>(&Credentials::open(&bot.secret)?, ("delete", request))
            .await
            .map(|_| ())
    }

    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>> {
        let (kind, message, key) =
            wire::parse_locator(locator).ok_or(BotError::Invalid("this is not a Lark file"))?;
        let credentials = Credentials::open(&bot.secret)?;
        let token = self.tokens.get(&credentials).await?;
        let request = self
            .client
            .get(self.url(&["im", "v1", "messages", message, "resources", key])?)
            .query(&[("type", kind)])
            .bearer_auth(token.expose());
        let response = http::send(request.timeout(http::TRANSFER_TIMEOUT)).await?;
        let status = response.status().as_u16();
        if status == 200 || status >= 500 {
            return http::file_body(response, limit).await;
        }
        // The answer says whether asking again can help.
        let answer: Answer<Nothing> = http::json(response).await?;
        if answer.token_expired() {
            self.tokens.forget(&credentials);
        }
        answer
            .result(status)
            .and_then(|_| Err(BotError::Unclear.into()))
    }
}

/// A message's time.
fn at(milliseconds: &str) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(milliseconds.parse().ok()?)
}
