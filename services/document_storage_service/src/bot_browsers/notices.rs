//! Tells a bot's owner that its browser needs them: a `ping` from the bot that
//! opens the conversation or run it is about, on their phone too.

use std::collections::HashSet;
use std::sync::Arc;

use bot_id::BotId;
use bots_core::browser_access::{
    models::Site,
    ports::{BrowserNotices, TakeoverAsk},
};
use bots_outbound::{
    browser_sessions::PgBrowserSessions,
    owner_language::{Wording, wording_of},
};
use entity_kind::EntityType;
use model_notifications::{PingAgent, PingMetadata};
use notification_core::{models::SendNotificationRequestBuilder, service::NotificationIngress};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

/// The namespace the notices' ids are derived in, so sending one again creates
/// no second one. Fixed forever.
const NOTICE_ID_NAMESPACE: Uuid = Uuid::from_u128(0x2f4b_90d7_5a1e_4c36_8e02_b7c9_416d_f0a5);

/// The most of a bot's words a notice quotes; the request holds them whole.
const LONGEST_REASON: usize = 200;

/// Sends browser notices through the notification ingress.
pub(super) struct IngressBrowserNotices<Ingress> {
    pub(super) ingress: Arc<Ingress>,
    pub(super) db: PgPool,
    pub(super) browsers: PgBrowserSessions,
}

/// A bot's words on one line, cut where they get long: they may quote a page.
fn quoted(reason: &str) -> String {
    let line = reason
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if line.chars().count() <= LONGEST_REASON {
        return line;
    }
    let mut cut: String = line.chars().take(LONGEST_REASON).collect();
    cut.push('…');
    cut
}

impl<Ingress: NotificationIngress> IngressBrowserNotices<Ingress> {
    /// Send `body` in the owner's language. `event` names what happened, so a
    /// repeat is the same notice.
    async fn send(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        browser_session: &str,
        event: &str,
        body: impl Fn(Wording) -> String,
    ) -> Result<(), Report> {
        let storage = |error: sqlx::Error| rootcause::report!(error).into_dynamic();
        let wording = wording_of(&self.db, owner.as_ref())
            .await
            .map_err(storage)?;
        let sender = sqlx::query!(
            "SELECT name, avatar_url FROM bots WHERE id = $1",
            bot.as_uuid()
        )
        .fetch_optional(&self.db)
        .await
        .map_err(storage)?;
        let entity = match self.browsers.opener(bot, browser_session).await? {
            Some(session) => EntityType::AgentSession.with_entity_string(session.to_string()),
            None => EntityType::User.with_entity_string(owner.to_string()),
        };

        let request = SendNotificationRequestBuilder {
            notification_entity: entity,
            secondary_notification_entity: None,
            notification: PingMetadata {
                body: body(wording),
                entity_name: None,
                agent: sender.map(|sender| PingAgent {
                    id: bot.as_uuid(),
                    name: sender.name,
                    avatar_url: sender.avatar_url,
                }),
                message: None,
            },
            sender_id: None,
            recipient_ids: HashSet::from([owner.clone()]),
        }
        .into_request_with_id(Uuid::new_v5(
            &NOTICE_ID_NAMESPACE,
            format!("{browser_session}:{event}").as_bytes(),
        ))
        .with_apns()
        .with_conn_gateway();
        self.ingress
            .send_notification(request)
            .await
            .map(drop)
            .map_err(|error| {
                rootcause::report!("could not tell an owner about a browser: {error}")
                    .into_dynamic()
            })
    }
}

#[async_trait::async_trait]
impl<Ingress: NotificationIngress> BrowserNotices for IngressBrowserNotices<Ingress> {
    async fn ready_to_start(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<(), Report> {
        let site = site.as_str();
        // It may wait again later in the same browser.
        let event = format!("ready:{}", chrono::Utc::now().timestamp() / 60);
        self.send(
            owner,
            bot,
            browser_session,
            &event,
            |wording| match wording {
                Wording::English => format!(
                    "I'm ready to start on {site}. Open my browser's screen: I work there only \
                     while you watch."
                ),
                Wording::Russian => format!(
                    "Готов начать на {site}. Откройте экран моего браузера: там я работаю, только \
                     пока вы смотрите."
                ),
            },
        )
        .await
    }

    async fn takeover_wanted(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        ask: TakeoverAsk<'_>,
    ) -> Result<(), Report> {
        let (site, reason) = (site.as_str(), quoted(ask.reason));
        let event = format!(
            "{}:{}",
            ask.request_id,
            if ask.reminder { "reminder" } else { "asked" }
        );
        self.send(owner, bot, ask.browser_session, &event, |wording| {
            match (wording, ask.reminder) {
                (Wording::English, false) => format!(
                    "I need you in my browser on {site}: “{reason}”. I'll wait for 30 minutes."
                ),
                (Wording::English, true) => format!(
                    "I'm still waiting for you in my browser on {site}: “{reason}”. 15 minutes \
                     are left."
                ),
                (Wording::Russian, false) => format!(
                    "Нужна ваша помощь в моём браузере на {site}: «{reason}». Жду 30 минут."
                ),
                (Wording::Russian, true) => format!(
                    "Всё ещё жду вас в моём браузере на {site}: «{reason}». Осталось 15 минут."
                ),
            }
        })
        .await
    }

    async fn sign_in_needed(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<(), Report> {
        let site = site.as_str();
        self.send(
            owner,
            bot,
            browser_session,
            "sign-in-needed",
            |wording| match wording {
                Wording::English => format!(
                    "Sign-in needed on {site}. I closed the browser, and my automations won't \
                     open that site until you sign in. Ask me in a chat when you have a minute."
                ),
                Wording::Russian => format!(
                    "Нужен вход на {site}. Браузер закрыт, и мои автоматизации не откроют этот \
                     сайт, пока вы не войдёте. Напишите мне в чат, когда будет минута."
                ),
            },
        )
        .await
    }
}
