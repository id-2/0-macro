//! The app's credentials, and the short-lived token they are exchanged for.

use crate::http;
use messenger_bot_core::bot::{BotError, BotResult};
use reqwest::Client;
use rox_kms::SecretString;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Lark issues a new token when the current one has less than this left.
const RENEW_BEFORE: Duration = Duration::from_secs(20 * 60);

/// The app's id or secret is wrong.
const BAD_CREDENTIALS: [i64; 3] = [10_003, 10_014, 99_991_543];

/// What the person entered; sealed as JSON.
#[derive(Serialize, Deserialize)]
pub(super) struct Credentials {
    pub app_id: String,
    pub app_secret: String,
}

impl Credentials {
    pub(super) fn seal(&self) -> BotResult<SecretString> {
        serde_json::to_string(self)
            .map(SecretString::new)
            .map_err(|_| BotError::Invalid("the app's credentials are not text").into())
    }

    pub(super) fn open(secret: &SecretString) -> BotResult<Self> {
        serde_json::from_str(secret.expose()).map_err(|_| BotError::Unauthorized.into())
    }
}

#[derive(Deserialize)]
struct Issued {
    code: i64,
    tenant_access_token: Option<String>,
    #[serde(default)]
    expire: u64,
}

/// A token, usable until a moment.
struct Token {
    value: SecretString,
    secret: String,
    until: Instant,
}

/// Tokens by app, in memory only.
pub(super) struct Tokens {
    client: Client,
    base_url: String,
    issued: Mutex<HashMap<String, Token>>,
}

impl Tokens {
    pub(super) fn new(client: Client, base_url: String) -> Self {
        Self {
            client,
            base_url,
            issued: Mutex::default(),
        }
    }

    pub(super) fn forget(&self, credentials: &Credentials) {
        if let Ok(mut issued) = self.issued.lock() {
            issued.remove(&credentials.app_id);
        }
    }

    /// The app's token, from memory or from Lark.
    pub(super) async fn get(&self, credentials: &Credentials) -> BotResult<SecretString> {
        if let Ok(issued) = self.issued.lock()
            && let Some(token) = issued.get(&credentials.app_id)
            // Someone else's secret for the same app proves nothing.
            && token.secret == credentials.app_secret
            && Instant::now() < token.until
        {
            return Ok(SecretString::new(token.value.expose().to_owned()));
        }
        let request = self
            .client
            .post(format!(
                "{}/open-apis/auth/v3/tenant_access_token/internal",
                self.base_url
            ))
            .json(credentials);
        // Nothing was asked of Lark yet, so any failure here is repeatable.
        let answer: Issued = async { http::json(http::send(request).await?).await }
            .await
            .map_err(http::nothing_posted)?;
        let value = match (answer.code, answer.tenant_access_token) {
            (0, Some(value)) => value,
            (super::wire::RATE_LIMITED, _) => {
                return Err(BotError::RateLimited {
                    retry_after: Duration::from_secs(5),
                }
                .into());
            }
            (code, _) if BAD_CREDENTIALS.contains(&code) => {
                return Err(BotError::Unauthorized.into());
            }
            // A refusal Macro does not know must not delete a working secret.
            _ => return Err(BotError::Unreachable.into()),
        };
        if let Ok(mut issued) = self.issued.lock() {
            let now = Instant::now();
            issued.retain(|_, token| now < token.until);
            issued.insert(
                credentials.app_id.clone(),
                Token {
                    value: SecretString::new(value.clone()),
                    secret: credentials.app_secret.clone(),
                    until: now + Duration::from_secs(answer.expire).saturating_sub(RENEW_BEFORE),
                },
            );
        }
        Ok(SecretString::new(value))
    }
}
