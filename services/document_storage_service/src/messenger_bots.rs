//! Messengers people reach through a bot of their own: composition of the
//! `messenger_bot` crate, and the background work of connected bots (reading
//! events, sending, downloading files).
//!
//! Off by default: a messenger is on when `MESSENGER_BOT_PROVIDERS` names it.

use anyhow::{Context as _, bail};
use external_chat_core::models::ExternalChatProvider;
use external_chat_outbound::signals::{Signal, trace_context};
use messenger_bot_core::{
    bot::{BotMessenger, Messengers},
    provider::BotChatProvider,
    service::BotService,
    worker::BotWorker,
};
use messenger_bot_outbound::{
    bitrix24::Bitrix24Messenger,
    http::{self, PublicWeb},
    kms::KmsTokenCipher,
    lark::LarkMessenger,
    max::MaxMessenger,
    pg::PgBotRepository,
    telegram::TelegramMessenger,
    vk_teams::VkTeamsMessenger,
};
use rox_kms::{Kms, KmsKeyId};
use service_urls::{LarkApiUrl, MaxBotApiUrl, TelegramBotApiUrl};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tokio::{sync::Semaphore, task::JoinSet};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::Instrument as _;

/// Accounts one replica reads at a time; each holds one request open.
const READERS: usize = 256;
/// Sends and downloads in flight per replica.
const SENDS: usize = 16;
const DOWNLOADS: usize = 4;
/// How soon a due account is picked up.
const POLL_TICK: Duration = Duration::from_secs(1);
/// Finds sends and downloads whose retry is due or whose signal was lost.
const SWEEP: Duration = Duration::from_secs(5);
/// Ends what still waits for a messenger while none is on.
const EXPIRE: Duration = Duration::from_secs(60);

/// The messengers that are on, and what seals their tokens. Without a key
/// none is.
#[derive(Default)]
pub(crate) struct Setup {
    messengers: Messengers,
    key: Option<KmsKeyId>,
}

/// Read the configuration.
pub(crate) fn setup(
    providers: Option<&str>,
    key: Option<&str>,
    max_authority: Option<&str>,
) -> anyhow::Result<Setup> {
    let names: Vec<&str> = providers
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        tracing::info!("no MESSENGER_BOT_PROVIDERS: messenger bots are off");
        return Ok(Setup::default());
    }
    let key = key.context("MESSENGER_BOT_PROVIDERS needs MESSENGER_BOT_KMS_KEY_ID")?;
    let key = KmsKeyId::new(key.to_owned()).context("MESSENGER_BOT_KMS_KEY_ID is not a KMS key")?;
    let client = http::client().context("the messengers' HTTP client")?;
    let web = PublicWeb::new(Vec::new()).context("the HTTP client of entered addresses")?;
    let adapters = names
        .into_iter()
        .map(|name| -> anyhow::Result<Arc<dyn BotMessenger>> {
            Ok(match name.parse::<ExternalChatProvider>() {
                Ok(ExternalChatProvider::Telegram) => Arc::new(TelegramMessenger::new(
                    client.clone(),
                    &TelegramBotApiUrl::new()?,
                )),
                Ok(ExternalChatProvider::Max) => {
                    let pem = max_authority.context(
                        "MESSENGER_BOT_PROVIDERS names max: MAX_API_CA_CERTIFICATE is missing",
                    )?;
                    let authorities = http::certificates(pem)
                        .context("MAX_API_CA_CERTIFICATE holds no PEM certificate")?;
                    let web = PublicWeb::new(authorities).context("MAX_API_CA_CERTIFICATE")?;
                    Arc::new(MaxMessenger::new(web, &MaxBotApiUrl::new()?))
                }
                Ok(ExternalChatProvider::VkTeams) => Arc::new(VkTeamsMessenger::new(web.clone())),
                Ok(ExternalChatProvider::Bitrix24) => Arc::new(Bitrix24Messenger::new(web.clone())),
                Ok(ExternalChatProvider::Lark) => {
                    Arc::new(LarkMessenger::new(client.clone(), &LarkApiUrl::new()?))
                }
                _ => bail!("MESSENGER_BOT_PROVIDERS names {name:?}, which has no bot adapter"),
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(Setup {
        messengers: Messengers::new(adapters),
        key: Some(key),
    })
}

/// Parts of the external chat composition.
pub(crate) struct Bots {
    /// Serves added chats; also those of a messenger that was turned off.
    pub provider: BotChatProvider,
    /// Whom a chat list change reaches.
    pub repository: Arc<PgBotRepository>,
    /// The caller's own bots; one of a messenger that was turned off can
    /// still be disconnected.
    pub service: Arc<BotService>,
}

/// Build the use cases and start the workers of the messengers that are on.
pub(crate) fn build(
    Setup { messengers, key }: Setup,
    kms: impl Kms + 'static,
    pool: PgPool,
    tracker: &TaskTracker,
    cancellation: &CancellationToken,
) -> Bots {
    let repository = Arc::new(PgBotRepository::new(pool.clone()));
    let cipher = Arc::new(match key {
        Some(key) => KmsTokenCipher::new(kms, key),
        None => KmsTokenCipher::reader(kms),
    });
    let worker = BotWorker::new(messengers.clone(), repository.clone(), cipher.clone());
    if messengers.is_empty() {
        tracker.spawn(expire(worker, cancellation.clone()));
    } else {
        tracker.spawn(read_events(worker.clone(), cancellation.clone()));
        tracker.spawn(deliver(
            pool.clone(),
            worker.clone(),
            Work::Sends,
            cancellation.clone(),
        ));
        tracker.spawn(deliver(pool, worker, Work::Downloads, cancellation.clone()));
    }
    Bots {
        provider: BotChatProvider::new(messengers.clone(), repository.clone()),
        service: Arc::new(BotService::new(messengers, repository.clone(), cipher)),
        repository,
    }
}

/// While no messenger is on, a claim takes nothing and only ends the sends
/// that waited too long.
async fn expire(worker: BotWorker, cancellation: CancellationToken) {
    let mut tick = tokio::time::interval(EXPIRE);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = cancellation.cancelled() => return,
            _ = tick.tick() => {}
        }
        async {
            if let Err(error) = worker.claim_sends(1).await {
                tracing::warn!(error = %error, "Expiring messenger sends will retry");
            }
        }
        .instrument(tracing::info_span!("messenger_bot.expire"))
        .await;
    }
}

/// Lease due accounts and read each in its own task. On shutdown the readers
/// stop between batches and give their accounts back.
async fn read_events(worker: BotWorker, cancellation: CancellationToken) {
    let readers = Arc::new(Semaphore::new(READERS));
    let mut running = JoinSet::new();
    let mut tick = tokio::time::interval(POLL_TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = cancellation.cancelled() => break,
            _ = tick.tick() => {}
        }
        while running.try_join_next().is_some() {}
        let free = readers.available_permits();
        if free == 0 {
            continue;
        }
        let claimed = match worker.claim_polls(i64::try_from(free).unwrap_or(1)).await {
            Ok(claimed) => claimed,
            Err(error) => {
                tracing::warn!(error = %error, "Leasing messenger bots will retry");
                continue;
            }
        };
        for poll in claimed {
            let Ok(permit) = readers.clone().try_acquire_owned() else {
                break;
            };
            let (worker, stop) = (worker.clone(), cancellation.clone());
            running.spawn(async move {
                // The span of `poll` reports a failure.
                let _ = worker.poll(poll, &stop).await;
                drop(permit);
            });
        }
    }
    while running.join_next().await.is_some() {}
}

/// The two queues; a slow download never holds up a message.
#[derive(Clone, Copy)]
enum Work {
    Sends,
    Downloads,
}

impl Work {
    const fn slots(self) -> usize {
        match self {
            Self::Sends => SENDS,
            Self::Downloads => DOWNLOADS,
        }
    }
}

/// Work through one queue on `NOTIFY`, on a sweep, and whenever a slot frees
/// up: one slow messenger holds its own slots only.
async fn deliver(pool: PgPool, worker: BotWorker, work: Work, cancellation: CancellationToken) {
    let Some(mut listener) =
        crate::external_chat::listen(&pool, &[messenger_bot_core::signals::WORK], &cancellation)
            .await
    else {
        return;
    };
    let mut running = JoinSet::new();
    let mut sweep = tokio::time::interval(SWEEP);
    sweep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let traceparent = tokio::select! {
            () = cancellation.cancelled() => break,
            _ = sweep.tick() => None,
            Some(_) = running.join_next() => None,
            received = listener.recv() => match received {
                Ok(notification) => {
                    Signal::parse(notification.payload()).and_then(|signal| signal.traceparent)
                }
                Err(error) => {
                    tracing::warn!(error = %error, "Messenger bot listener reconnecting");
                    None
                }
            }
        };
        while !cancellation.is_cancelled() {
            while running.try_join_next().is_some() {}
            let free = work.slots().saturating_sub(running.len());
            let free = i64::try_from(free).unwrap_or(0);
            if free == 0 {
                break;
            }
            let claimed = match work {
                Work::Sends => send(&worker, free, &mut running).await,
                Work::Downloads => {
                    download(&worker, free, traceparent.as_deref(), &mut running).await
                }
            };
            if claimed == 0 {
                break;
            }
        }
    }
    // Claimed work is finished before stopping, and nothing new claimed.
    while running.join_next().await.is_some() {}
}

/// Dispatch sends that wait, each in the trace of its request. Returns how
/// many there were.
async fn send(worker: &BotWorker, limit: i64, running: &mut JoinSet<()>) -> usize {
    let claimed = match worker.claim_sends(limit).await {
        Ok(claimed) => claimed,
        Err(error) => {
            tracing::warn!(error = %error, "Claiming messenger sends will retry");
            return 0;
        }
    };
    let count = claimed.len();
    for send in claimed {
        let span = tracing::info_span!("messenger_bot.dispatch", send_id = %send.id);
        trace_context::adopt(&span, send.traceparent.as_deref());
        let worker = worker.clone();
        running.spawn(
            async move {
                // The span of `send` reports a failure.
                let _ = worker.send(&send).await;
            }
            .instrument(span),
        );
    }
    count
}

/// Download attachments that wait. Returns how many there were.
async fn download(
    worker: &BotWorker,
    limit: i64,
    traceparent: Option<&str>,
    running: &mut JoinSet<()>,
) -> usize {
    let claimed = match worker.claim_downloads(limit).await {
        Ok(claimed) => claimed,
        Err(error) => {
            tracing::warn!(error = %error, "Claiming messenger downloads will retry");
            return 0;
        }
    };
    let count = claimed.len();
    for download in claimed {
        let span = tracing::info_span!(
            "messenger_bot.import",
            chat_id = %download.attachment.chat_id
        );
        trace_context::adopt(&span, traceparent);
        let worker = worker.clone();
        running.spawn(
            async move {
                let _ = worker.download(&download).await;
            }
            .instrument(span),
        );
    }
    count
}

#[cfg(test)]
mod test;
