//! Sites, saved logins and what a browser session was opened with.

use chrono::{DateTime, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The longest domain name DNS allows.
const LONGEST_NAME: usize = 253;

/// The longest part of a domain name between two dots.
const LONGEST_LABEL: usize = 63;

/// Last labels that name a machine or a private network, not a website.
const PRIVATE_NAMES: [&str; 3] = ["localhost", "local", "internal"];

/// The text is not the domain name of a website.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("enter a site's domain name, such as example.com")]
pub struct InvalidSite;

/// A website: a domain name in lowercase ASCII, standing for itself and
/// everything under it. Never an address, a port or a single label.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, ToSchema)]
#[serde(transparent)]
pub struct Site(String);

impl Site {
    /// Read a host name. A name with a trailing dot is the same site as one
    /// without. An international name has to be in its ASCII form, as a
    /// browser reports it.
    pub fn parse(host: &str) -> Result<Self, InvalidSite> {
        let host = host.trim();
        let name = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
        let labels: Vec<&str> = name.split('.').collect();
        let well_formed = |label: &&str| {
            (1..=LONGEST_LABEL).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        };
        let Some(last) = labels.last() else {
            return Err(InvalidSite);
        };
        // A browser reads a name whose last label is a number as an address.
        let is_address = last.starts_with(|first: char| first.is_ascii_digit());
        if labels.len() < 2
            || name.len() > LONGEST_NAME
            || !labels.iter().all(well_formed)
            || is_address
            || PRIVATE_NAMES.contains(last)
        {
            return Err(InvalidSite);
        }
        Ok(Self(name))
    }

    /// The domain name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `other` is this site or lies under it.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        is_under(&other.0, &self.0)
    }
}

/// Whether the domain name `name` is `parent` or lies under it.
pub(super) fn is_under(name: &str, parent: &str) -> bool {
    name.strip_suffix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// A site a bot may visit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotSite {
    /// The site.
    pub site: Site,
    /// When the owner added it.
    pub added_at: DateTime<Utc>,
}

/// A site a bot is signed in to, without the login itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotLogin {
    /// The site.
    pub site: Site,
    /// When the owner last signed in.
    pub saved_at: DateTime<Utc>,
    /// When the bot stops using it.
    pub expires_at: DateTime<Utc>,
}

/// The cookies and storage that make up a login, as the browser gave them.
/// It has no serialized form, and printing it prints nothing of it.
pub struct LoginSecret(Vec<u8>);

impl LoginSecret {
    /// Keep `bytes` out of logs.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The login, for the cipher and the browser only.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for LoginSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LoginSecret(..)")
    }
}

/// An encrypted login, one field per column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedLogin {
    /// The scheme that produced it.
    pub encryption_version: i16,
    /// The encrypted login.
    pub ciphertext: Vec<u8>,
    /// The data key, wrapped by the key service.
    pub encrypted_data_key: Vec<u8>,
    /// The nonce.
    pub nonce: Vec<u8>,
    /// The key that wrapped the data key.
    pub kms_key_id: String,
}

/// What a bot may do in its browser at this moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentAccess {
    /// Its owner.
    pub user_id: RoxUserIdStr<'static>,
    /// Whether it is paused.
    pub paused: bool,
    /// The sites it may visit.
    pub sites: Vec<Site>,
    /// Goes up when a site is removed or a login is revoked, so a browser
    /// opened before that is recognized.
    pub revision: i64,
}

/// What became of a site the owner added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddedSite {
    /// It is on the list, now or already.
    Listed(BotSite),
    /// The list is full.
    Full,
    /// The bot is gone.
    NoBot,
}
