//! What the browsers of personal bots share: the sites their owners allow and
//! the logins kept for them.

use std::sync::Arc;

use anyhow::Context;
use bots_core::browser_access::{BrowserAccess, BrowserLogins, ports::LoginCipher};
use bots_outbound::{
    browser_access::PgBrowserAccess,
    browser_access_kms::{KmsLoginCipher, NoLoginKey},
};
use rox_kms::{Kms, KmsKeyId};
use sqlx::PgPool;

use crate::extensions_runtime::rox_hosts;

#[cfg(test)]
mod test;

/// The sites and logins of every bot's browser.
pub(crate) struct BotBrowsers {
    pub(crate) access: Arc<BrowserAccess<PgBrowserAccess>>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "no browser runtime is connected yet")
    )]
    pub(crate) logins: BrowserLogins<PgBrowserAccess>,
}

/// Compose them. Without `login_key` no login is ever stored; a key that is
/// not one fails startup.
pub(crate) fn compose(
    db: &PgPool,
    kms: impl Kms + 'static,
    login_key: Option<&str>,
) -> anyhow::Result<BotBrowsers> {
    let access = Arc::new(BrowserAccess::new(
        PgBrowserAccess::new(db.clone()),
        rox_hosts()?,
    ));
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
