//! The MAX bot API, <https://dev.max.ru/docs-api>.
//!
//! Events are read with `GET /updates`, for one reader at a time and not
//! while the bot has a webhook. MAX recommends webhooks for production: it
//! limits how often updates are read and how long they are kept, without
//! saying how much. A bot gets a group's events as its administrator only.

mod wire;

use crate::http::{self, PublicWeb};
use async_trait::async_trait;
use external_chat_core::models::{Capabilities, ExternalChatProvider, Mutation};
use messenger_bot_core::bot::{
    Batch, BotConnection, BotDescriptor, BotError, BotIdentity, BotMessenger, BotResult,
    ConnectField, ConnectFields, OutgoingFile, PollRequest, SentMessage,
};
use reqwest::{
    Method,
    multipart::{Form, Part},
};
use rox_kms::SecretString;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use service_urls::MaxBotApiUrl;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use uuid::Uuid;
use wire::{Done, Me, Sent, Subscriptions, Update, Updates, UploadUrl, Video};

#[cfg(test)]
mod test;

/// Characters of a text, also under a file.
const TEXT_LIMIT: u32 = 4000;
const TOKEN: &str = "token";
/// Events carry no chat names; a name read less than this ago is used again.
const NAME_TTL: Duration = Duration::from_secs(600);
/// Names kept in memory.
const NAMES: usize = 10_000;
/// Pauses while MAX processes an uploaded file.
const PROCESSING: [Duration; 5] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

/// The adapter.
pub struct MaxMessenger {
    web: PublicWeb,
    base_url: String,
    names: Mutex<HashMap<(Uuid, i64), (Instant, wire::ChatInfo)>>,
}

impl MaxMessenger {
    /// Talk to the bot API at `base_url`. `web` has to trust the authority
    /// that signs MAX's certificate.
    pub fn new(web: PublicWeb, base_url: &MaxBotApiUrl) -> Self {
        Self {
            web,
            base_url: base_url.as_str().trim_end_matches('/').to_owned(),
            names: Mutex::default(),
        }
    }

    /// Call `path` with a query and an optional JSON body, in its own span.
    #[tracing::instrument(name = "max.request", skip_all, fields(operation, outcome))]
    async fn call<T: DeserializeOwned>(
        &self,
        token: &str,
        (operation, method, path): (&'static str, Method, &str),
        query: &[(&str, &str)],
        body: Option<&Value>,
        timeout: Option<Duration>,
    ) -> BotResult<T> {
        let span = tracing::Span::current();
        span.record("operation", operation);
        let mut request = self
            .web
            .client()
            .request(method, format!("{}{path}", self.base_url))
            .header(reqwest::header::AUTHORIZATION, token)
            .query(query);
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        let result = async {
            let response = http::send(request).await?;
            match response.status().as_u16() {
                200 => http::json(response).await,
                status => Err(wire::refusal(
                    status,
                    http::json(response).await.unwrap_or_default(),
                )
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

    /// The chat an event names, from memory or from MAX. `None` when MAX
    /// does not show it to the bot.
    async fn chat(&self, bot: &BotConnection, chat: i64) -> BotResult<Option<wire::ChatInfo>> {
        let key = (bot.account_id, chat);
        if let Ok(names) = self.names.lock()
            && let Some((read, info)) = names.get(&key)
            && read.elapsed() < NAME_TTL
        {
            return Ok(Some(info.clone()));
        }
        let path = format!("/chats/{chat}");
        let info: wire::ChatInfo = match self
            .call(
                bot.secret.expose(),
                ("chat", Method::GET, &path),
                &[],
                None,
                None,
            )
            .await
        {
            Ok(info) => info,
            Err(error) if matches!(error.current_context(), BotError::Rejected { .. }) => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        if let Ok(mut names) = self.names.lock() {
            if names.len() >= NAMES {
                names.clear();
            }
            names.insert(key, (Instant::now(), info.clone()));
        }
        Ok(Some(info))
    }

    fn forget(&self, bot: &BotConnection, chat: i64) {
        if let Ok(mut names) = self.names.lock() {
            names.remove(&(bot.account_id, chat));
        }
    }

    async fn post(&self, bot: &BotConnection, chat: &str, body: &Value) -> BotResult<SentMessage> {
        self.call::<Sent>(
            bot.secret.expose(),
            ("send", Method::POST, "/messages"),
            &[("chat_id", chat)],
            Some(body),
            None,
        )
        .await?
        .message()
    }

    /// Upload a file; returns its attachment for a message.
    async fn upload(&self, bot: &BotConnection, file: OutgoingFile) -> BotResult<Value> {
        let kind = wire::upload_type(file.kind, &file.mime);
        let target: UploadUrl = self
            .call(
                bot.secret.expose(),
                ("upload_url", Method::POST, "/uploads"),
                &[("type", kind)],
                None,
                None,
            )
            .await?;
        let part = Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.mime)
            .map_err(|_| BotError::Invalid("the file has no valid type"))?;
        let url = self.web.check(&target.url)?;
        let response = http::send(
            self.web
                .client()
                .post(url)
                .multipart(Form::new().part("data", part))
                .timeout(http::TRANSFER_TIMEOUT),
        )
        .await?;
        if !response.status().is_success() {
            return Err(BotError::Rejected {
                code: "file_refused",
            }
            .into());
        }
        // Video and audio are named by the first answer, others by this one.
        let payload = match target.token {
            Some(token) => json!({ "token": token }),
            None => http::json::<Value>(response).await?,
        };
        Ok(json!([{ "type": kind, "payload": payload }]))
    }
}

/// The query value of a list of update types.
fn update_types() -> String {
    wire::UPDATES.join(",")
}

fn with_reply(mut body: Value, reply_to: Option<&str>) -> Value {
    if let Some(mid) = reply_to {
        body["link"] = json!({ "type": "reply", "mid": mid });
    }
    body
}

#[async_trait]
impl BotMessenger for MaxMessenger {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::Max,
            fields: vec![ConnectField {
                name: TOKEN,
                secret: true,
            }],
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
        let token = fields.require(TOKEN)?;
        if !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(BotError::Unauthorized.into());
        }
        let me: Me = self
            .call(token, ("me", Method::GET, "/me"), &[], None, None)
            .await?;
        let webhooks: Subscriptions = self
            .call(
                token,
                ("subscriptions", Method::GET, "/subscriptions"),
                &[],
                None,
                None,
            )
            .await?;
        if !webhooks.subscriptions.is_empty() {
            return Err(BotError::InUse.into());
        }
        Ok(BotIdentity {
            base_url: self.base_url.clone(),
            id: me.user_id.to_string(),
            name: me.first_name,
            username: me.username,
            reads_all_messages: None,
            secret: SecretString::new(token.to_owned()),
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        let (wait, types) = (request.wait.as_secs().to_string(), update_types());
        let mut query = vec![
            ("limit", "100"),
            ("timeout", wait.as_str()),
            ("types", types.as_str()),
        ];
        if let Some(marker) = request.cursor {
            query.push(("marker", marker));
        }
        let read: Updates = self
            .call(
                bot.secret.expose(),
                ("updates", Method::GET, "/updates"),
                &query,
                None,
                Some(request.wait + Duration::from_secs(15)),
            )
            .await?;
        let mut events = Vec::new();
        for update in read.updates {
            // An update of a kind or shape Macro does not know is passed over.
            let Ok(update) = serde_json::from_value::<Update>(update) else {
                continue;
            };
            // The bot's own messages are stored when they are sent.
            if update.is_by(&bot.bot_id) {
                continue;
            }
            if update.renames() {
                self.forget(bot, update.chat());
            }
            let chat = if update.needs_chat() {
                self.chat(bot, update.chat()).await?
            } else {
                None
            };
            events.extend(update.events(chat.as_ref()));
        }
        Ok(Batch {
            events,
            next_cursor: read.marker.map(|marker| marker.to_string()),
        })
    }

    async fn send_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        self.post(bot, chat, &with_reply(json!({ "text": text }), reply_to))
            .await
    }

    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        mut file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let caption = file.caption.take();
        // Nothing is posted before this succeeds, so a failure is repeatable.
        let attachments = self.upload(bot, file).await.map_err(http::nothing_posted)?;
        let body = with_reply(
            json!({ "text": caption, "attachments": attachments }),
            reply_to,
        );
        let mut pauses = PROCESSING.into_iter();
        loop {
            match self.post(bot, chat, &body).await {
                Err(error)
                    if *error.current_context()
                        == (BotError::Rejected {
                            code: wire::NOT_READY,
                        }) =>
                {
                    let Some(pause) = pauses.next() else {
                        return Err(error);
                    };
                    tokio::time::sleep(pause).await;
                }
                result => return result,
            }
        }
    }

    async fn edit_text(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            bot.secret.expose(),
            ("edit", Method::PUT, "/messages"),
            &[("message_id", source_id)],
            Some(&json!({ "text": text })),
            None,
        )
        .await?
        .result()
    }

    async fn delete_message(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            bot.secret.expose(),
            ("delete", Method::DELETE, "/messages"),
            &[("message_id", source_id)],
            None,
            None,
        )
        .await?
        .result()
    }

    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>> {
        let Some(token) = locator.strip_prefix(wire::VIDEO) else {
            return self.web.download(locator, limit).await;
        };
        // A video is linked by token; its addresses are short-lived.
        let mut path = url::Url::parse("https://path/videos")
            .map_err(|_| BotError::Invalid("the video has no address"))?;
        path.path_segments_mut()
            .map_err(|()| BotError::Invalid("the video has no address"))?
            .push(token);
        let video: Video = self
            .call(
                bot.secret.expose(),
                ("video", Method::GET, path.path()),
                &[],
                None,
                None,
            )
            .await?;
        let url = video.address().ok_or(BotError::Rejected {
            code: "file_unavailable",
        })?;
        self.web.download(url, limit).await
    }
}
