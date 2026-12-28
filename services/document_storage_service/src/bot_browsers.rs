//! The browsers of personal bots: the sites their owners allow, the logins
//! kept for them, and, where a runtime is configured, the browsers themselves.

use std::sync::Arc;

use anyhow::Context;
use bots_core::browser_access::{
    BrowserAccess, BrowserLogins,
    ports::{LoginCipher, OpenBrowsers},
};
use bots_outbound::{
    browser_access::PgBrowserAccess,
    browser_access_kms::{KmsLoginCipher, NoLoginKey},
    browser_sessions::PgBrowserSessions,
};
use extension_packages::agent_browser::{BrowserRuntime, CloudflareBrowsers, CloudflareConfig};
use integrations_core::{models::Status, service::ConnectionManagementService};
use notification_core::service::NotificationIngress;
use rox_kms::{Kms, KmsKeyId};
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_outbound::{PgBotSessions, pg_bot_run_ledger::run_admission};
use sqlx::PgPool;

use crate::extensions_runtime::rox_hosts;

mod charges;
mod notices;
mod service;
mod storage;
#[cfg(test)]
mod test;
mod tools;

pub(crate) use service::BotBrowserService;
pub(crate) use tools::{BrowserTools, WithBrowser};

use notices::IngressBrowserNotices;
use service::ConnectedServices;

/// The sites and logins of every bot's browser.
pub(crate) struct BotBrowsers {
    pub(crate) access: Arc<BrowserAccess<PgBrowserAccess>>,
    pub(crate) logins: BrowserLogins<PgBrowserAccess>,
}

fn access(db: &PgPool) -> anyhow::Result<BrowserAccess<PgBrowserAccess>> {
    Ok(BrowserAccess::new(
        PgBrowserAccess::new(db.clone()),
        rox_hosts()?,
    ))
}

/// Compose them. Without `login_key` no login is ever stored; a key that is
/// not one fails startup.
pub(crate) fn compose(
    db: &PgPool,
    kms: impl Kms + 'static,
    login_key: Option<&str>,
) -> anyhow::Result<BotBrowsers> {
    let access = Arc::new(access(db)?);
    let cipher: Arc<dyn LoginCipher> = match login_key {
        Some(key) => {
            let key: KmsKeyId = key
                .parse()
                .context("BOT_BROWSER_LOGIN_KMS_KEY_ID is not a KMS key")?;
            Arc::new(KmsLoginCipher::writer(kms, key))
        }
        None => {
            tracing::info!("no BOT_BROWSER_LOGIN_KMS_KEY_ID: bots' browser logins are not stored");
            Arc::new(NoLoginKey)
        }
    };
    Ok(BotBrowsers {
        logins: BrowserLogins::new(Arc::clone(&access), cipher),
        access,
    })
}

/// The access an owner changes, which closes their bot's `open` browsers when
/// they take something away.
pub(crate) fn owners_access(
    db: &PgPool,
    open: Option<Arc<dyn OpenBrowsers>>,
) -> anyhow::Result<Arc<BrowserAccess<PgBrowserAccess>>> {
    let access = access(db)?;
    Ok(Arc::new(match open {
        Some(open) => access.closing(open),
        None => access,
    }))
}

/// Cloudflare's browsers, or `None` unless both the account and the token are
/// set. A wrong one leaves bots without browsers; the service starts anyway.
pub(crate) fn cloudflare(
    account_id: Option<&str>,
    api_token: Option<&str>,
) -> Option<CloudflareBrowsers> {
    // Not a closure: its result couldn't borrow from its argument.
    fn set(value: Option<&str>) -> Option<&str> {
        value.map(str::trim).filter(|value| !value.is_empty())
    }
    let (account_id, api_token) = match (set(account_id), set(api_token)) {
        (Some(account_id), Some(api_token)) => (account_id, api_token),
        (None, None) => {
            tracing::info!("no Cloudflare account for bots' browsers: bots have none");
            return None;
        }
        _ => {
            tracing::error!(
                "bots have no browsers: BOT_BROWSER_CLOUDFLARE_ACCOUNT_ID and \
                 BOT_BROWSER_CLOUDFLARE_API_TOKEN go together"
            );
            return None;
        }
    };
    CloudflareConfig::new(account_id.to_owned(), api_token.to_owned())
        .and_then(CloudflareBrowsers::new)
        // Neither the code nor the detail holds the token.
        .inspect_err(|error| {
            tracing::error!(
                code = error.code,
                detail = error.detail,
                "bots have no browsers: Cloudflare's settings are not usable"
            );
        })
        .ok()
}

/// What an owner connected, by the connections of this process.
struct OwnersConnections<Connections>(Option<Connections>);

#[async_trait::async_trait]
impl<Connections: ConnectionManagementService> ConnectedServices
    for OwnersConnections<Connections>
{
    async fn of(&self, owner: &RoxUserIdStr<'static>) -> anyhow::Result<Vec<String>> {
        let Some(connections) = &self.0 else {
            return Ok(Vec::new());
        };
        let listed = connections
            .list(owner)
            .await
            .context("could not read what an owner connected")?;
        Ok(listed
            .iter()
            .filter(|connector| connector.status() == Status::Connected)
            .map(|connector| connector.name().to_owned())
            .collect())
    }
}

/// Give bots the browsers of `runtime`, at `price_per_hour_micros` of their
/// owners' daily limits.
pub(crate) fn connect<Runtime, Ingress, Connections>(
    db: &PgPool,
    browsers: &BotBrowsers,
    runtime: Runtime,
    ingress: Arc<Ingress>,
    connections: Option<Connections>,
    price_per_hour_micros: u32,
) -> Arc<BotBrowserService<Runtime>>
where
    Runtime: BrowserRuntime + 'static,
    Ingress: NotificationIngress,
    Connections: ConnectionManagementService,
{
    let store = PgBrowserSessions::new(db.clone());
    Arc::new(BotBrowserService {
        runtime: Arc::new(runtime),
        db: db.clone(),
        access: Arc::clone(&browsers.access),
        logins: browsers.logins.clone(),
        notices: Arc::new(IngressBrowserNotices {
            ingress,
            db: db.clone(),
            browsers: store.clone(),
        }),
        store,
        services: Arc::new(OwnersConnections(connections)),
        sessions: PgBotSessions::new(db.clone()),
        limits: run_admission(db.clone()),
        price_per_hour_micros: i64::from(price_per_hour_micros),
    })
}
