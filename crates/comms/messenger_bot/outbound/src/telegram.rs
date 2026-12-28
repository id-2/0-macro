//! The Telegram Bot API, <https://core.telegram.org/bots/api>.
//!
//! Events are read with `getUpdates`, which works for one reader at a time and
//! not while the bot has a webhook; Macro never removes someone's webhook.
//! Telegram keeps unread updates for 24 hours, gives a bot no earlier
//! messages, does not list its chats and does not report deletions.

mod wire;

use crate::http;
use async_trait::async_trait;
use external_chat_core::models::{Capabilities, ExternalChatProvider, MediaKind, Mutation};
use messenger_bot_core::bot::{
    Batch, BotConnection, BotDescriptor, BotError, BotIdentity, BotMessenger, BotResult,
    ConnectField, ConnectFields, OutgoingFile, PollRequest, SentMessage,
};
use reqwest::{
    Client,
    multipart::{Form, Part},
};
use rox_kms::SecretString;
use serde_json::{Value, json};
use service_urls::TelegramBotApiUrl;
use std::time::Duration;
use wire::{Answer, File, Me, Sent, Update, WebhookInfo};

#[cfg(test)]
mod test;

/// Characters of a text message, counted after entities are parsed.
const TEXT_LIMIT: u32 = 4096;
/// Characters under a file.
const CAPTION_LIMIT: u32 = 1024;
/// Larger images are sent as documents.
const PHOTO_LIMIT_BYTES: usize = 10 * 1024 * 1024;
const TOKEN: &str = "token";

/// The adapter.
pub struct TelegramMessenger {
    client: Client,
    base_url: String,
}

impl TelegramMessenger {
    /// Talk to the Bot API at `base_url`.
    pub fn new(client: Client, base_url: &TelegramBotApiUrl) -> Self {
        Self {
            client,
            base_url: base_url.as_str().trim_end_matches('/').to_owned(),
        }
    }

    fn url(base: &str, token: &str, method: &str) -> String {
        format!("{base}/bot{token}/{method}")
    }

    /// Call a method and take its result, in its own span.
    #[tracing::instrument(name = "telegram.request", skip_all, fields(method, outcome))]
    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        token: &str,
        method: &'static str,
        body: Body,
        timeout: Option<Duration>,
    ) -> BotResult<T> {
        let span = tracing::Span::current();
        span.record("method", method);
        let request = self.client.post(Self::url(&self.base_url, token, method));
        let request = match body {
            Body::Json(body) => request.json(&body),
            Body::Form(form) => request.multipart(form),
        };
        let request = match timeout {
            Some(timeout) => request.timeout(timeout),
            None => request,
        };
        let result = async {
            let response = http::send(request).await?;
            let status = response.status().as_u16();
            if status >= 500 {
                return Err(BotError::Unclear.into());
            }
            http::json::<Answer<T>>(response).await?.result(status)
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
}

/// A request body.
enum Body {
    Json(Value),
    Form(Form),
}

/// `<bot id>:<secret>`; it becomes part of the URL.
fn is_token(token: &str) -> bool {
    token.split_once(':').is_some_and(|(id, secret)| {
        !id.is_empty()
            && id.bytes().all(|byte| byte.is_ascii_digit())
            && secret.len() >= 30
            && secret
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    })
}

/// Telegram's ids are numbers; ours are text.
fn number(id: &str) -> BotResult<i64> {
    id.parse()
        .map_err(|_| BotError::Invalid("this is not a Telegram id").into())
}

/// A message's id is unique in its chat only until a group becomes a
/// supergroup: that is another chat with ids of its own. So ours name both.
fn source_id(chat: i64, message: i64) -> String {
    format!("{chat}:{message}")
}

/// The messenger's id of a message of `chat`.
fn message_id(chat: i64, source_id: &str) -> BotResult<i64> {
    let (its_chat, message) = source_id
        .split_once(':')
        .ok_or(BotError::Invalid("this is not a Telegram message"))?;
    if number(its_chat)? != chat {
        return Err(BotError::Rejected {
            code: "message_moved",
        }
        .into());
    }
    number(message)
}

/// A message from before the group became a supergroup is answered without
/// the quote.
fn reply_parameters(chat: i64, reply_to: Option<&str>) -> Option<Value> {
    let id = message_id(chat, reply_to?).ok()?;
    Some(json!({ "message_id": id, "allow_sending_without_reply": true }))
}

/// The method and the form field for a file.
fn upload_method(file: &OutgoingFile) -> (&'static str, &'static str) {
    match file.kind {
        MediaKind::Image if file.bytes.len() <= PHOTO_LIMIT_BYTES => ("sendPhoto", "photo"),
        MediaKind::Video => ("sendVideo", "video"),
        MediaKind::Audio if file.mime == "audio/ogg" => ("sendVoice", "voice"),
        MediaKind::Audio if matches!(file.mime.as_str(), "audio/mpeg" | "audio/mp4") => {
            ("sendAudio", "audio")
        }
        MediaKind::Image | MediaKind::Audio | MediaKind::Document => ("sendDocument", "document"),
    }
}

#[async_trait]
impl BotMessenger for TelegramMessenger {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::Telegram,
            fields: vec![ConnectField {
                name: TOKEN,
                secret: true,
            }],
            capabilities: Capabilities {
                text_limit_chars: Some(TEXT_LIMIT),
                caption_limit_chars: Some(CAPTION_LIMIT),
                mutations: vec![Mutation::Edit, Mutation::Delete],
                ..Capabilities::default()
            },
            lists_chats: false,
            reports_edits: true,
            reports_deletions: false,
        }
    }

    async fn identify(&self, fields: &ConnectFields) -> BotResult<BotIdentity> {
        let token = fields.require(TOKEN)?;
        if !is_token(token) {
            return Err(BotError::Unauthorized.into());
        }
        let me: Me = self
            .call(token, "getMe", Body::Json(json!({})), None)
            .await?;
        let webhook: WebhookInfo = self
            .call(token, "getWebhookInfo", Body::Json(json!({})), None)
            .await?;
        if !webhook.url.is_empty() {
            return Err(BotError::InUse.into());
        }
        Ok(BotIdentity {
            base_url: self.base_url.clone(),
            id: me.id.to_string(),
            name: me.first_name,
            username: me.username,
            reads_all_messages: me.can_read_all_group_messages,
            secret: SecretString::new(token.to_owned()),
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        let offset = request.cursor.map(number).transpose()?;
        let updates: Vec<Value> = self
            .call(
                bot.secret.expose(),
                "getUpdates",
                Body::Json(json!({
                    "offset": offset,
                    "limit": 100,
                    "timeout": request.wait.as_secs(),
                    "allowed_updates": wire::UPDATES,
                })),
                Some(request.wait + Duration::from_secs(15)),
            )
            .await?;
        // Asking from the next id on confirms these, once they are stored.
        let next_cursor = updates
            .iter()
            .filter_map(|update| update["update_id"].as_i64())
            .max()
            .map(|last| (last + 1).to_string());
        // An update of another shape must not hold up the ones after it.
        let events = updates
            .into_iter()
            .filter_map(|update| match serde_json::from_value::<Update>(update) {
                Ok(update) => Some(update),
                Err(_) => {
                    tracing::warn!(code = "unknown_update", "Skipped a Telegram update");
                    None
                }
            })
            .flat_map(Update::events)
            .collect();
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
        let chat = number(chat)?;
        let mut body = json!({ "chat_id": chat, "text": text });
        if let Some(reply) = reply_parameters(chat, reply_to) {
            body["reply_parameters"] = reply;
        }
        self.call::<Sent>(bot.secret.expose(), "sendMessage", Body::Json(body), None)
            .await?
            .message(chat)
    }

    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let chat = number(chat)?;
        let (method, field) = upload_method(&file);
        let part = Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.mime)
            .map_err(|_| BotError::Invalid("the file has no valid type"))?;
        let mut form = Form::new()
            .text("chat_id", chat.to_string())
            .part(field, part);
        if let Some(caption) = file.caption {
            form = form.text("caption", caption);
        }
        if let Some(reply) = reply_parameters(chat, reply_to) {
            form = form.text("reply_parameters", reply.to_string());
        }
        self.call::<Sent>(
            bot.secret.expose(),
            method,
            Body::Form(form),
            Some(http::TRANSFER_TIMEOUT),
        )
        .await?
        .message(chat)
    }

    async fn edit_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        let chat = number(chat)?;
        let message = message_id(chat, source_id)?;
        let edit = |method, field: &str| {
            let mut body = json!({ "chat_id": chat, "message_id": message });
            body[field] = Value::from(text);
            self.call::<Value>(bot.secret.expose(), method, Body::Json(body), None)
        };
        let result = match edit("editMessageText", "text").await {
            // The text of a message with a file is its caption.
            Err(error)
                if *error.current_context()
                    == (BotError::Rejected {
                        code: wire::NO_TEXT,
                    }) =>
            {
                edit("editMessageCaption", "caption").await
            }
            result => result,
        };
        match result {
            Err(error)
                if *error.current_context()
                    == (BotError::Rejected {
                        code: wire::NOT_MODIFIED,
                    }) =>
            {
                Ok(())
            }
            result => result.map(|_| ()),
        }
    }

    async fn delete_message(
        &self,
        bot: &BotConnection,
        chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        let chat = number(chat)?;
        let body = json!({ "chat_id": chat, "message_id": message_id(chat, source_id)? });
        self.call::<Value>(bot.secret.expose(), "deleteMessage", Body::Json(body), None)
            .await
            .map(|_| ())
    }

    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>> {
        let token = bot.secret.expose();
        let file: File = self
            .call(
                token,
                "getFile",
                Body::Json(json!({ "file_id": locator })),
                None,
            )
            .await?;
        let path = file
            .file_path
            .filter(|path| {
                !path
                    .split('/')
                    .any(|part| part.is_empty() || part.starts_with('.'))
            })
            .ok_or(BotError::Rejected {
                code: "file_unavailable",
            })?;
        let mut url = url::Url::parse(&self.base_url)
            .map_err(|_| BotError::Invalid("the Telegram address is not a URL"))?;
        url.path_segments_mut()
            .map_err(|()| BotError::Invalid("the Telegram address is not a URL"))?
            .pop_if_empty()
            .extend(["file", &format!("bot{token}")])
            .extend(path.split('/'));
        http::file(self.client.get(url), limit).await
    }
}
