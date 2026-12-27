//! The browsers a personal bot has open, as its owner sees and controls them.
//!
//! A program may see that a browser is open and close it. Its screen, and
//! taking it over and handing it back, are for the owner in person: whoever has
//! the screen's link sees everything on it.

use crate::{
    action_modes::models::Caller,
    browser_access::{BrowserAccess, BrowserAccessError, ports::BrowserAccessRepo},
};
use async_trait::async_trait;
use bot_id::BotId;
use chrono::{DateTime, Utc};
use rootcause::Report;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;
use utoipa::ToSchema;

/// Whether a bot can have a browser, and the one it has open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotBrowser {
    /// Whether bots here can open browsers at all.
    pub available: bool,
    /// The one its owner most likely means: one that waits for them, else the
    /// newest.
    pub session: Option<BotBrowserSession>,
}

/// An open browser of a bot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotBrowserSession {
    /// Its id.
    pub id: String,
    /// The host of the page it is on; absent on a blank one.
    pub host: Option<String>,
    /// The page's address, without what follows its path.
    pub url: Option<String>,
    /// Changes when another tab comes on screen, as when a sign-in opens in a
    /// window of its own: a screen's link shows one tab, so ask for a new one
    /// then. Absent while it isn't known. It names and opens nothing.
    #[serde(default)]
    pub tab: Option<String>,
    /// When it was opened.
    pub opened_at: DateTime<Utc>,
    /// Whose turn it is.
    pub state: BotBrowserState,
    /// What the bot asked its owner last; absent when they took over unasked.
    pub request: Option<BotBrowserRequest>,
}

/// Whose turn it is in a bot's browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotBrowserState {
    /// The bot's.
    Working,
    /// The bot asked its owner to take over, and waits.
    Waiting,
    /// The owner's.
    Taken,
}

/// A bot's request that its owner takes its browser over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotBrowserRequest {
    /// Its id.
    pub id: String,
    /// What the owner is asked to do, in the bot's words.
    pub reason: String,
    /// Where it stands.
    pub status: BotBrowserRequestStatus,
    /// When the bot asked.
    pub created_at: DateTime<Utc>,
    /// When the wait, or the owner's time in the browser, is up.
    pub expires_at: DateTime<Utc>,
}

/// Where a request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotBrowserRequestStatus {
    /// The owner has not come yet.
    Waiting,
    /// The owner has the browser.
    Taken,
    /// They did it and handed the browser back.
    Completed,
    /// They won't do it.
    Cancelled,
    /// They didn't come in time.
    Expired,
    /// The browser closed, or they left it alone, before they were done.
    Interrupted,
}

/// Whether the owner only looks at the screen or also uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotBrowserScreenMode {
    /// Only look.
    View,
    /// Use the mouse and keyboard; they have to take over first.
    Control,
}

/// How the owner gives the browser back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BotBrowserHandBack {
    /// They did what was needed; their login is kept.
    Done,
    /// They didn't.
    Cancelled,
}

/// The address of a live screen. Whoever has it sees the screen, so it goes
/// into the owner's own response and nowhere else: it has no serialized form,
/// and printing it prints nothing of it.
pub struct ScreenAddress(String);

impl ScreenAddress {
    /// Keep `url` out of logs.
    #[must_use]
    pub fn new(url: String) -> Self {
        Self(url)
    }

    /// The address, for the owner's response.
    #[must_use]
    pub fn into_secret_url(self) -> String {
        self.0
    }
}

impl std::fmt::Debug for ScreenAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ScreenAddress(..)")
    }
}

/// Why something wasn't done with a bot's browser.
#[derive(Debug, Error)]
pub enum BrowserScreenError {
    /// Not the owner, or not in person.
    #[error(transparent)]
    Access(#[from] BrowserAccessError),
    /// The bot has no such browser.
    #[error("not found")]
    NotFound,
    /// The browser was closed.
    #[error("This browser is closed.")]
    Closed,
    /// Somebody has to take the browser over first.
    #[error("Take control of the browser first.")]
    NotTaken,
    /// The takeover ended, or changed while this was asked.
    #[error("The browser changed meanwhile. Look at it again.")]
    Changed,
    /// The page isn't on the bot's list of sites.
    #[error("Go back to a site on the bot's list first.")]
    PageNotListed,
    /// The page was Rox, or the bot's sites changed: the browser was closed.
    #[error("The bot may no longer use this browser, so it was closed.")]
    Refused,
    /// The browser service is busy or doesn't answer.
    #[error("The browser can't be reached now. Try again.")]
    Unavailable,
    /// Storage failed.
    #[error("internal error")]
    Internal(Report),
}

type Result<T> = std::result::Result<T, BrowserScreenError>;

/// The browsers themselves. It checks no caller. Object-safe: services hold it
/// erased.
#[async_trait]
pub trait BrowserControl: Send + Sync + 'static {
    /// The browser to show the owner of `bot`.
    async fn current(&self, bot: BotId) -> Result<Option<BotBrowserSession>>;

    /// Make a new link to the screen of a browser of `bot`.
    async fn screen(
        &self,
        bot: BotId,
        session: &str,
        mode: BotBrowserScreenMode,
    ) -> Result<ScreenAddress>;

    /// The owner takes over; the bot's steps are refused until they are done.
    async fn take_over(&self, bot: BotId, session: &str) -> Result<()>;

    /// The owner gives the browser back.
    async fn hand_back(&self, bot: BotId, session: &str, given: BotBrowserHandBack) -> Result<()>;

    /// Close a browser. Safe to repeat.
    async fn close(&self, bot: BotId, session: &str) -> Result<()>;
}

/// The owner's way to their bots' browsers.
pub struct BrowserScreens<Repo> {
    access: Arc<BrowserAccess<Repo>>,
    /// `None` where no browser runtime is configured.
    control: Option<Arc<dyn BrowserControl>>,
}

impl<Repo: BrowserAccessRepo> BrowserScreens<Repo> {
    /// The browsers behind `control`, for the owners `access` knows.
    pub fn new(access: Arc<BrowserAccess<Repo>>, control: Option<Arc<dyn BrowserControl>>) -> Self {
        Self { access, control }
    }

    /// Whether the bot can have a browser, and the one it has open.
    pub async fn browser(&self, caller: &Caller, bot: BotId) -> Result<BotBrowser> {
        self.access.admit(caller, bot, false).await?;
        let session = match &self.control {
            Some(control) => control.current(bot).await?,
            None => None,
        };
        Ok(BotBrowser {
            available: self.control.is_some(),
            session,
        })
    }

    /// Make a new link to a browser's screen, for the owner in person.
    pub async fn screen(
        &self,
        caller: &Caller,
        bot: BotId,
        session: &str,
        mode: BotBrowserScreenMode,
    ) -> Result<ScreenAddress> {
        self.control(caller, bot, true)
            .await?
            .screen(bot, session, mode)
            .await
    }

    /// The owner in person takes a browser over.
    pub async fn take_over(&self, caller: &Caller, bot: BotId, session: &str) -> Result<()> {
        self.control(caller, bot, true)
            .await?
            .take_over(bot, session)
            .await
    }

    /// The owner in person gives a browser back.
    pub async fn hand_back(
        &self,
        caller: &Caller,
        bot: BotId,
        session: &str,
        given: BotBrowserHandBack,
    ) -> Result<()> {
        self.control(caller, bot, true)
            .await?
            .hand_back(bot, session, given)
            .await
    }

    /// Close a browser. A program may do this.
    pub async fn close(&self, caller: &Caller, bot: BotId, session: &str) -> Result<()> {
        self.control(caller, bot, false)
            .await?
            .close(bot, session)
            .await
    }

    async fn control(
        &self,
        caller: &Caller,
        bot: BotId,
        in_person: bool,
    ) -> Result<&dyn BrowserControl> {
        self.access.admit(caller, bot, in_person).await?;
        self.control.as_deref().ok_or(BrowserScreenError::NotFound)
    }
}
