//! Bitrix24 chatbots 2.0,
//! <https://apidocs.bitrix24.com/api-reference/chat-bots/chat-bots-v2/index.html>.
//!
//! The person enters an inbound webhook of their portal with the `imbot`
//! scope. Bitrix24 has no ready bot to connect, so connecting registers one,
//! and disconnecting leaves it there. It is a `supervisor`: an ordinary bot is
//! told only of the group messages that mention it. The portal keeps unread
//! events for 24 hours; there is no long polling.

mod wire;

use crate::http::{self, PublicWeb};
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::Utc;
use external_chat_core::models::{Capabilities, ExternalChatProvider, Mutation};
use messenger_bot_core::bot::{
    Batch, BotConnection, BotDescriptor, BotError, BotIdentity, BotMessenger, BotResult,
    ConnectField, ConnectFields, OutgoingFile, PollRequest, SentMessage,
};
use rox_kms::SecretString;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::time::Duration;
use url::Url;
use wire::{Answer, Done, Events, FileLink, Refusal, Registered, Sent, Uploaded};

#[cfg(test)]
mod test;

const TEXT_LIMIT: u32 = 20_000;
const WEBHOOK: &str = "webhook_url";
/// The bot's name in the portal.
const NAME: &str = "Rox";

/// The adapter.
pub struct Bitrix24Messenger {
    web: PublicWeb,
}

/// An inbound webhook, and what is derived from it. The bot's token is not
/// random: registering again returns the existing bot and keeps its token.
struct Webhook {
    url: Url,
    bot_code: String,
    bot_token: String,
}

impl Webhook {
    /// `https://<portal>/rest/<user>/<code>/`.
    fn parse(web: &PublicWeb, entered: &str) -> BotResult<Self> {
        const SHAPE: BotError =
            BotError::Invalid("the webhook must look like https://<portal>/rest/<user>/<code>/");
        let mut url = web.check(entered)?;
        let path = url.path().trim_matches('/').to_owned();
        let ["rest", user, code] = path.split('/').collect::<Vec<_>>()[..] else {
            return Err(SHAPE.into());
        };
        if user.parse::<u64>().is_err()
            || code.is_empty()
            || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(SHAPE.into());
        }
        url.set_query(None);
        url.set_fragment(None);
        url.set_path(&format!("/rest/{user}/{code}/"));
        let derive = |purpose: &str, length: usize| {
            let digest = Sha256::digest(format!("{purpose}:{url}"));
            let mut text: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
            text.truncate(length);
            text
        };
        Ok(Self {
            bot_code: format!("rox_{}", derive("rox bot code", 12)),
            bot_token: derive("rox bot token", 40),
            url,
        })
    }
}

impl Bitrix24Messenger {
    /// Talk to the portals people name.
    pub const fn new(web: PublicWeb) -> Self {
        Self { web }
    }

    /// Call a method, in its own span.
    #[tracing::instrument(name = "bitrix24.request", skip_all, fields(method, outcome))]
    async fn call<T: DeserializeOwned>(
        &self,
        webhook: &Webhook,
        method: &'static str,
        mut body: Value,
        timeout: Option<Duration>,
    ) -> BotResult<T> {
        let span = tracing::Span::current();
        span.record("method", method);
        let result: BotResult<T> = async {
            body["botToken"] = Value::from(webhook.bot_token.as_str());
            let url = webhook
                .url
                .join(method)
                .map_err(|_| BotError::Invalid("the webhook is not an address"))?;
            let mut request = self.web.client().post(url).json(&body);
            if let Some(timeout) = timeout {
                request = request.timeout(timeout);
            }
            let response = http::send(request).await?;
            match response.status().as_u16() {
                200 => Ok(http::json::<Answer<T>>(response).await?.result),
                status => {
                    let refusal = http::json::<Refusal>(response).await.unwrap_or_default();
                    Err(refusal.meaning(status).into())
                }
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

    fn webhook(&self, bot: &BotConnection) -> BotResult<Webhook> {
        Webhook::parse(&self.web, bot.secret.expose())
    }
}

/// Bitrix24's ids are numbers; ours are text.
fn number(id: &str) -> BotResult<i64> {
    id.parse()
        .map_err(|_| BotError::Invalid("this is not a Bitrix24 id").into())
}

/// Bitrix24 answers with the id only.
fn sent(id: i64) -> SentMessage {
    SentMessage {
        source_id: id.to_string(),
        sent_at: Utc::now(),
    }
}

#[async_trait]
impl BotMessenger for Bitrix24Messenger {
    fn descriptor(&self) -> BotDescriptor {
        BotDescriptor {
            provider: ExternalChatProvider::Bitrix24,
            fields: vec![ConnectField {
                name: WEBHOOK,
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
        let webhook = Webhook::parse(&self.web, fields.require(WEBHOOK)?)?;
        let registered: Registered = self
            .call(
                &webhook,
                "imbot.v2.Bot.register",
                json!({ "fields": {
                    "code": webhook.bot_code,
                    "botToken": webhook.bot_token,
                    "type": "supervisor",
                    "eventMode": "fetch",
                    "properties": { "name": NAME },
                } }),
                None,
            )
            .await?;
        Ok(BotIdentity {
            base_url: webhook.url.origin().ascii_serialization(),
            id: registered.bot.id.to_string(),
            name: NAME.to_owned(),
            username: None,
            // Another type means that the portal did not make a supervisor.
            reads_all_messages: Some(registered.bot.kind == "supervisor"),
            secret: SecretString::new(webhook.url.into()),
        })
    }

    async fn poll(&self, bot: &BotConnection, request: PollRequest<'_>) -> BotResult<Batch> {
        let bot_id = number(&bot.bot_id)?;
        let mut body = json!({ "botId": bot_id, "limit": 100 });
        if let Some(offset) = request.cursor {
            body["offset"] = Value::from(number(offset)?);
        }
        let read: Events = self
            .call(&self.webhook(bot)?, "imbot.v2.Event.get", body, None)
            .await?;
        Ok(Batch {
            next_cursor: (read.next_offset > 0).then(|| read.next_offset.to_string()),
            events: read.events(bot_id),
        })
    }

    async fn send_text(
        &self,
        bot: &BotConnection,
        chat: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        let mut fields = json!({ "message": text });
        if let Some(id) = reply_to {
            fields["replyId"] = Value::from(number(id)?);
        }
        let answer: Sent = self
            .call(
                &self.webhook(bot)?,
                "imbot.v2.Chat.Message.send",
                json!({ "botId": number(&bot.bot_id)?, "dialogId": chat, "fields": fields }),
                None,
            )
            .await?;
        Ok(sent(answer.id))
    }

    async fn send_file(
        &self,
        bot: &BotConnection,
        chat: &str,
        file: OutgoingFile,
        reply_to: Option<&str>,
    ) -> BotResult<SentMessage> {
        if reply_to.is_some() {
            return Err(BotError::Rejected {
                code: "file_reply_unsupported",
            }
            .into());
        }
        let mut fields = json!({
            "name": file.filename,
            "content": STANDARD.encode(&file.bytes),
        });
        if let Some(caption) = file.caption {
            fields["message"] = Value::from(caption);
        }
        let answer: Uploaded = self
            .call(
                &self.webhook(bot)?,
                "imbot.v2.File.upload",
                json!({ "botId": number(&bot.bot_id)?, "dialogId": chat, "fields": fields }),
                Some(http::TRANSFER_TIMEOUT),
            )
            .await?;
        Ok(sent(answer.message_id))
    }

    async fn edit_text(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
        text: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            &self.webhook(bot)?,
            "imbot.v2.Chat.Message.update",
            json!({
                "botId": number(&bot.bot_id)?,
                "messageId": number(source_id)?,
                "fields": { "message": text },
            }),
            None,
        )
        .await?
        .done()
    }

    async fn delete_message(
        &self,
        bot: &BotConnection,
        _chat: &str,
        source_id: &str,
    ) -> BotResult<()> {
        self.call::<Done>(
            &self.webhook(bot)?,
            "imbot.v2.Chat.Message.delete",
            json!({ "botId": number(&bot.bot_id)?, "messageId": number(source_id)? }),
            None,
        )
        .await?
        .done()
    }

    async fn download(
        &self,
        bot: &BotConnection,
        locator: &str,
        limit: usize,
    ) -> BotResult<Vec<u8>> {
        let link: FileLink = self
            .call(
                &self.webhook(bot)?,
                "imbot.v2.File.download",
                json!({ "botId": number(&bot.bot_id)?, "fileId": number(locator)? }),
                None,
            )
            .await?;
        self.web.download(&link.download_url, limit).await
    }
}
