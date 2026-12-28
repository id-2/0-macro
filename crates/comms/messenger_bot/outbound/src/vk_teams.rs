//! The VK Teams bot API, <https://teams.vk.com/botapi/>.
//!
//! Each company has its own server, so the person enters its address too. The
//! server must be reachable from the internet over HTTPS. Events are read with
//! `events/get`; there is no request for earlier messages.

mod wire;

use crate::http::{self, PublicWeb};
use async_trait::async_trait;
use chrono::Utc;
use external_chat_core::models::{Capabilities, ExternalChatProvider, Mutation};
use messenger_bot_core::bot::{
    Batch, BotConnection, BotDescriptor, BotError, BotIdentity, BotMessenger, BotResult,
    ConnectField, ConnectFields, OutgoingFile, PollRequest, SentMessage,
};
use reqwest::multipart::{Form, Part};
use rox_kms::SecretString;
use serde::de::DeserializeOwned;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use wire::{Answer, Done, Events, FileInfo, Me, Sent};

#[cfg(test)]
mod test;

/// Macro's own limit, not one VK Teams states: the documented request carries
/// the text in its address, where a character takes up to nine bytes and
/// servers commonly accept eight thousand.
const TEXT_LIMIT: u32 = 800;
const TOKEN: &str = "token";
const SERVER: &str = "server_url";
/// Path of the API on every server.
const API_PATH: &str = "/bot/v1";

/// How long one read may ask for the names of files; the others are told by
/// their bytes.
const DESCRIBING: Duration = Duration::from_secs(20);

/// The adapter.
pub struct VkTeamsMessenger {
    web: PublicWeb,
}

impl VkTeamsMessenger {
    /// Talk to the servers people name.
    pub const fn new(web: PublicWeb) -> Self {
        Self { web }
    }

    /// The API address on the server a person entered, with or without the
    /// path.
    fn base_url(&self, entered: &str) -> BotResult<String> {
        let mut url = self.web.check(entered)?;
        url.set_query(None);
        url.set_fragment(None);
        if url.path() == "/" {
            url.set_path(API_PATH);
        }
        Ok(url.as_str().trim_end_matches('/').to_owned())
    }

    /// Call a method, in its own span.
    #[tracing::instrument(name = "vk_teams.request", skip_all, fields(method, outcome))]
    async fn call<T: DeserializeOwned>(
        &self,
        (base_url, token): (&str, &str),
        method: &'static str,
        query: &[(&str, &str)],
        file: Option<Form>,
        timeout: Option<Duration>,
    ) -> BotResult<T> {
        let span = tracing::Span::current();
        span.record("method", method);
        let result = async {
            let url = self.web.check(&format!("{base_url}/{method}"))?;
            let client = self.web.client();
            let mut request = match file {
                Some(form) => client.post(url).multipart(form),
                None => client.get(url),
            }
            .query(&[("token", token)])
            .query(query);
            if let Some(timeout) = timeout {
                request = request.timeout(timeout);
            }
            let response = http::send(request).await?;
            match response.status().as_u16() {
                200 => http::json::<Answer<T>>(response).await?.result(),
                401 => Err(BotError::Unauthorized.into()),
                429 => Err(BotError::RateLimited {
                    retry_after: Duration::from_secs(5),
                }
                .into()),
                500.. => Err(BotError::Unclear.into()),
                _ => Err(BotError::Rejected {
                    code: "messenger_refused",
                }
                .into()),
            }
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

    async fn file_info(&self, bot: &BotConnection, id: &str) -> BotResult<FileInfo> {
        self.call(access(bot), "files/getInfo", &[("fileId", id)], None, None)
            .await
    }
}

fn access(bot: &BotConnection) -> (&str, &str) {
    (&bot.base_url, bot.secret.expose())
}

/// VK Teams answers with the id only.
fn sent(sent: Sent) -> SentMessage {
    SentMessage {
        source_id: sent.msg_id,
        sent_at: Utc::now(),
    }
}

#[async_trait]
impl BotMessenger for VkTeamsMessenger {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::VkTeams,
            fields: vec![
                ConnectField {
                    name: SERVER,
                    secret: false,
                },
                ConnectField {
                    name: TOKEN,
                    secret: true,
                },
            ],
            capabilities: Capabilities {
                text_limit_chars: Some(TEXT_LIMIT),
                mutations: vec![Mutation::Edit, Mutation::Delete],
                ..Capabilities::default()
            },
            lists_chats: false,
            reports_edits: true,
            reports_deletions: true,
        }
    }

    async fn identify(&self, fields: &ConnectFields) -> BotResult<BotIdentity> {
        let base_url = self.base_url(fields.require(SERVER)?)?;
        let token = fields.require(TOKEN)?;
        let me: Me = self
            .call((&base_url, token), "self/get", &[], None, None)
            .await?;
        Ok(BotIdentity {
            id: me.user_id,
            name: me.first_name,
            username: me.nick,
            reads_all_messages: None,
            secret: SecretString::new(token.to_owned()),
            base_url,
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        let wait = request.wait.as_secs().to_string();
        let read: Events = self
            .call(
                access(bot),
                "events/get",
                &[
                    ("lastEventId", request.cursor.unwrap_or("0")),
                    ("pollTime", &wait),
                ],
                None,
                Some(request.wait + Duration::from_secs(15)),
            )
            .await?;
        let next_cursor = read.last_id().map(|last| last.to_string());
        let mut events = Vec::new();
        // The download asks again: a server that does not describe files now
        // must not hold up the events after them.
        let mut describes = true;
        let started = Instant::now();
        for event in read.known() {
            // An event names a file by its id only.
            let mut files = HashMap::new();
            for id in event.file_ids(request.added) {
                if !describes || started.elapsed() >= DESCRIBING {
                    break;
                }
                match self.file_info(bot, id).await {
                    Ok(info) => {
                        files.insert(id.to_owned(), info);
                    }
                    Err(error) => match error.current_context() {
                        BotError::Unauthorized => return Err(error),
                        BotError::Rejected { .. } => {}
                        _ => describes = false,
                    },
                }
            }
            events.extend(event.events(&bot.bot_id, &files));
        }
        Ok(Batch {
            events,
            next_cursor,
        })
    }

    async fn send_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let mut query = vec![("chatId", chat), ("text", text)];
        query.extend(reply_to.map(|id| ("replyMsgId", id)));
        self.call(access(bot), "messages/sendText", &query, None, None)
            .await
            .map(sent)
    }

    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let part = Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.mime)
            .map_err(|_| BotError::Invalid("the file has no valid type"))?;
        let mut query = vec![("chatId", chat)];
        query.extend(file.caption.as_deref().map(|caption| ("caption", caption)));
        query.extend(reply_to.map(|id| ("replyMsgId", id)));
        self.call(
            access(bot),
            "messages/sendFile",
            &query,
            Some(Form::new().part("file", part)),
            Some(http::TRANSFER_TIMEOUT),
        )
        .await
        .map(sent)
    }

    async fn edit_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            access(bot),
            "messages/editText",
            &[("chatId", chat), ("msgId", source_id), ("text", text)],
            None,
            None,
        )
        .await
        .map(|_| ())
    }

    async fn delete_message(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            access(bot),
            "messages/deleteMessages",
            &[("chatId", chat), ("msgId", source_id)],
            None,
            None,
        )
        .await
        .map(|_| ())
    }

    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>> {
        let info = self.file_info(bot, locator).await?;
        self.web.download(&info.url, limit).await
    }
}
