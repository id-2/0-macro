//! Where a personal bot's browser may go, and the logins it uses there.
//!
//! The owner keeps a list of sites per bot. Only they add to it; a program may
//! take a site off or revoke a login, which only narrows. The settings of the
//! browser extension play no part.
//!
//! Before each step a browser asks [`BrowserAccess::check`], in this order:
//! Rox's own hosts are refused whatever the list says, because the owner's
//! sign-in there would give the bot a person's session; then the bot has to be
//! live and not paused, its access unchanged since the browser opened, and the
//! site on the list; and on the sites Rox protects the owner has to be
//! watching.
//!
//! Logins are encrypted, belong to one bot and one site, and never reach the
//! model.

/// Sites, logins and what a session was opened with.
pub mod models;
/// What browser access needs from outside.
pub mod ports;
mod protected;

#[cfg(test)]
mod test;

pub use protected::is_protected;

use crate::action_modes::models::Caller;
use bot_id::BotId;
use chrono::{DateTime, TimeDelta, Utc};
use models::{
    AddedSite, BotLogin, BotSite, CurrentAccess, InvalidSite, LoginSecret, Site, is_under,
};
use ports::{BrowserAccessRepo, BrowserNotices, LoginCipher, NewLogin, OpenBrowsers, TakeoverAsk};
use rootcause::Report;
use std::sync::Arc;
use thiserror::Error;

/// How many sites one bot may have. A browser runtime takes at most 50 address
/// patterns for a session, and a site needs two: itself and what is under it.
pub const MAX_SITES: u16 = 25;

/// How long after its last sign the owner still counts as watching.
pub const PRESENCE_LIFETIME: TimeDelta = TimeDelta::seconds(60);

/// The longest a login is kept, however long its cookies would last.
pub const LOGIN_LIFETIME: TimeDelta = TimeDelta::days(30);

/// The longest id of a browser session a presence signal may name.
const LONGEST_SESSION_ID: usize = 128;

/// Why a browser step or a change to a bot's sites was refused.
#[derive(Debug, Error)]
pub enum BrowserAccessError {
    /// No such personal bot, site or login of this owner.
    #[error("not found")]
    NotFound,
    /// Only a person may let a bot visit a site, or be the one who watches.
    #[error("Only you can do this, not an agent or a program.")]
    PersonOnly,
    /// Not the name of a website.
    #[error("{0}")]
    InvalidSite(#[from] InvalidSite),
    /// The site is Rox itself, or contains it.
    #[error("A bot's browser cannot visit Rox.")]
    RoxSite,
    /// The list is full.
    #[error("A bot can have at most {MAX_SITES} sites. Remove one first.")]
    TooManySites,
    /// The site is not on the bot's list.
    #[error("This site is not on the bot's list. Only its owner can add it.")]
    NotAllowed,
    /// The bot is paused.
    #[error("This bot is paused.")]
    Paused,
    /// A site was removed or a login revoked after the browser opened.
    #[error("The owner's sites or logins changed, so this browser was closed. Stop here.")]
    AccessChanged,
    /// The owner is not watching a protected site.
    #[error(
        "On sites of banks, payment systems and government services the bot works only while its \
         owner watches the browser's screen."
    )]
    OwnerAway,
    /// Storage or the key service failed.
    #[error("internal error")]
    Internal(Report),
}

impl From<Report> for BrowserAccessError {
    fn from(report: Report) -> Self {
        Self::Internal(report)
    }
}

type Result<T> = std::result::Result<T, BrowserAccessError>;

/// The hosts of Rox itself: its web app, its sign-in and its APIs.
#[derive(Clone, Debug)]
pub struct RoxHosts(Vec<String>);

impl RoxHosts {
    /// The hosts, as the service's configuration names them.
    pub fn new(hosts: impl IntoIterator<Item = String>) -> Self {
        Self(
            hosts
                .into_iter()
                .map(|host| host.trim_end_matches('.').to_ascii_lowercase())
                .collect(),
        )
    }

    /// Whether `site` is one of them or lies under one.
    fn contain(&self, site: &Site) -> bool {
        self.0.iter().any(|host| is_under(site.as_str(), host))
    }

    /// Whether one of them lies under `site`.
    fn lie_under(&self, site: &Site) -> bool {
        self.0.iter().any(|host| is_under(host, site.as_str()))
    }
}

/// A page a bot's browser is on, or is about to open.
#[derive(Clone, Copy, Debug)]
pub struct Visit<'a> {
    /// The page's host.
    pub host: &'a str,
    /// The browser; `None` before there is one.
    pub browser_session: Option<&'a str>,
    /// The revision the browser was opened at.
    pub revision: i64,
}

/// The sites of personal bots.
pub struct BrowserAccess<Repo> {
    repo: Repo,
    rox: RoxHosts,
    open: Option<Arc<dyn OpenBrowsers>>,
}

impl<Repo: BrowserAccessRepo> BrowserAccess<Repo> {
    /// Browser access over its store, with the hosts no bot may visit.
    pub fn new(repo: Repo, rox: RoxHosts) -> Self {
        Self {
            repo,
            rox,
            open: None,
        }
    }

    /// Close a bot's `open` browsers at once when a site or a login is taken
    /// away, instead of at their next step.
    #[must_use]
    pub fn closing(mut self, open: Arc<dyn OpenBrowsers>) -> Self {
        self.open = Some(open);
        self
    }

    /// The sites the bot may visit.
    pub async fn sites(&self, caller: &Caller, bot: BotId) -> Result<Vec<BotSite>> {
        self.require_owner(caller, bot).await?;
        Ok(self.repo.sites(bot).await?)
    }

    /// Let the bot visit `host` and what is under it, from its next browser on.
    pub async fn add_site(&self, caller: &Caller, bot: BotId, host: &str) -> Result<BotSite> {
        self.require_owner(caller, bot).await?;
        if caller.is_program {
            return Err(BrowserAccessError::PersonOnly);
        }
        let site = Site::parse(host)?;
        if self.rox.contain(&site) || self.rox.lie_under(&site) {
            return Err(BrowserAccessError::RoxSite);
        }
        match self
            .repo
            .add_site(bot, &site, &caller.user, MAX_SITES)
            .await?
        {
            AddedSite::Listed(site) => Ok(site),
            AddedSite::Full => Err(BrowserAccessError::TooManySites),
            AddedSite::NoBot => Err(BrowserAccessError::NotFound),
        }
    }

    /// Take a site off the list and revoke its login. Browsers that are open
    /// are closed. A program may do this.
    pub async fn remove_site(&self, caller: &Caller, bot: BotId, host: &str) -> Result<()> {
        self.require_owner(caller, bot).await?;
        found(self.repo.remove_site(bot, &Site::parse(host)?).await?)?;
        self.close_open(bot).await;
        Ok(())
    }

    /// The sites the bot is signed in to.
    pub async fn logins(&self, caller: &Caller, bot: BotId) -> Result<Vec<BotLogin>> {
        self.require_owner(caller, bot).await?;
        Ok(self.repo.logins(bot, Utc::now()).await?)
    }

    /// Forget the bot's login for a site. Browsers that are open are closed.
    /// The site itself may keep the session until it ends there. A program may
    /// do this.
    pub async fn revoke_login(&self, caller: &Caller, bot: BotId, host: &str) -> Result<()> {
        self.require_owner(caller, bot).await?;
        found(self.repo.revoke_login(bot, &Site::parse(host)?).await?)?;
        self.close_open(bot).await;
        Ok(())
    }

    /// Close what the bot has open. What was taken away is gone already, and a
    /// browser that can't be closed now is refused its next step.
    async fn close_open(&self, bot: BotId) {
        let Some(open) = &self.open else {
            return;
        };
        if let Err(error) = open.close_all(bot).await {
            tracing::warn!(error = ?error, %bot, "a bot's browsers could not be closed");
        }
    }

    /// Whether `caller` may see the bot's browsers, or use one when `in_person`:
    /// that takes its owner in their own session.
    pub async fn admit(&self, caller: &Caller, bot: BotId, in_person: bool) -> Result<()> {
        self.require_owner(caller, bot).await?;
        if in_person && caller.is_program {
            return Err(BrowserAccessError::PersonOnly);
        }
        Ok(())
    }

    /// The owner has the screen of `browser_session` open. The app says so
    /// again and again while they do.
    pub async fn owner_watches(
        &self,
        caller: &Caller,
        bot: BotId,
        browser_session: &str,
    ) -> Result<()> {
        self.require_owner(caller, bot).await?;
        if caller.is_program {
            return Err(BrowserAccessError::PersonOnly);
        }
        if !(1..=LONGEST_SESSION_ID).contains(&browser_session.len()) {
            return Err(BrowserAccessError::NotFound);
        }
        self.repo
            .record_presence(bot, browser_session, Utc::now())
            .await?;
        Ok(())
    }

    /// What a browser opened now may visit, and the revision to check it by.
    pub async fn for_new_session(&self, bot: BotId) -> Result<CurrentAccess> {
        self.live(bot).await
    }

    /// Whether the bot may act on a page. Asked before every step and about
    /// the page it led to, redirects included.
    pub async fn check(&self, bot: BotId, visit: Visit<'_>) -> Result<()> {
        self.listed_site(bot, visit).await?;
        // A host that is not a site is refused above.
        if !is_protected(&Site::parse(visit.host)?) {
            return Ok(());
        }
        let watched = match visit.browser_session {
            Some(session) => self.is_watched(bot, session).await?,
            None => false,
        };
        if watched {
            Ok(())
        } else {
            Err(BrowserAccessError::OwnerAway)
        }
    }

    /// Whether the owner has the screen of `browser_session` open now.
    pub async fn is_watched(&self, bot: BotId, browser_session: &str) -> Result<bool> {
        let last = self.repo.last_presence(bot, browser_session).await?;
        Ok(is_watching(last, Utc::now()))
    }

    /// The listed site a page belongs to, whoever is watching: where the owner
    /// may hand the browser back, and whose login is saved then.
    pub async fn listed_site(&self, bot: BotId, visit: Visit<'_>) -> Result<Site> {
        let page = Site::parse(visit.host).map_err(|_| BrowserAccessError::NotAllowed)?;
        if self.rox.contain(&page) {
            return Err(BrowserAccessError::RoxSite);
        }
        let access = self.live(bot).await?;
        if access.revision != visit.revision {
            return Err(BrowserAccessError::AccessChanged);
        }
        most_specific(access.sites, &page).ok_or(BrowserAccessError::NotAllowed)
    }

    /// Tell the owner their bot waits for them to watch.
    pub async fn call_owner(
        &self,
        notices: &dyn BrowserNotices,
        bot: BotId,
        host: &str,
        browser_session: &str,
    ) -> Result<()> {
        let access = self.live(bot).await?;
        notices
            .ready_to_start(&access.user_id, bot, &Site::parse(host)?, browser_session)
            .await?;
        Ok(())
    }

    /// Tell the owner their bot asks them to take its browser over.
    pub async fn ask_owner(
        &self,
        notices: &dyn BrowserNotices,
        bot: BotId,
        host: &str,
        ask: TakeoverAsk<'_>,
    ) -> Result<()> {
        let access = self.live(bot).await?;
        notices
            .takeover_wanted(&access.user_id, bot, &Site::parse(host)?, ask)
            .await?;
        Ok(())
    }

    /// Tell the owner that nobody signed the bot in to `site` in time.
    pub async fn say_sign_in_needed(
        &self,
        notices: &dyn BrowserNotices,
        bot: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<()> {
        let access = self.live(bot).await?;
        notices
            .sign_in_needed(&access.user_id, bot, site, browser_session)
            .await?;
        Ok(())
    }

    /// The site on the bot's list that covers `host`, whatever browser is open.
    pub async fn site_covering(&self, bot: BotId, host: &str) -> Result<Site> {
        let page = Site::parse(host).map_err(|_| BrowserAccessError::NotAllowed)?;
        most_specific(self.live(bot).await?.sites, &page).ok_or(BrowserAccessError::NotAllowed)
    }

    async fn live(&self, bot: BotId) -> Result<CurrentAccess> {
        let access = self
            .repo
            .access(bot)
            .await?
            .ok_or(BrowserAccessError::NotFound)?;
        if access.paused {
            return Err(BrowserAccessError::Paused);
        }
        Ok(access)
    }

    async fn require_owner(&self, caller: &Caller, bot: BotId) -> Result<()> {
        let access = self.repo.access(bot).await?;
        found(access.is_some_and(|access| access.user_id == caller.user))
    }
}

/// The saved logins of personal bots. Only the bot's browser reads them.
pub struct BrowserLogins<Repo> {
    access: Arc<BrowserAccess<Repo>>,
    cipher: Arc<dyn LoginCipher>,
}

impl<Repo> Clone for BrowserLogins<Repo> {
    fn clone(&self) -> Self {
        Self {
            access: Arc::clone(&self.access),
            cipher: Arc::clone(&self.cipher),
        }
    }
}

impl<Repo: BrowserAccessRepo> BrowserLogins<Repo> {
    /// Logins of the bots of `access`, encrypted by `cipher`.
    pub fn new(access: Arc<BrowserAccess<Repo>>, cipher: Arc<dyn LoginCipher>) -> Self {
        Self { access, cipher }
    }

    /// The bot's logins, for a browser about to open. One that no longer
    /// decrypts is left out: the site asks to sign in again.
    pub async fn load(&self, bot: BotId) -> Result<Vec<LoginSecret>> {
        let mut logins = Vec::new();
        let stored = self.access.repo.sealed_logins(bot, Utc::now()).await?;
        for (site, sealed) in stored {
            match self.cipher.open(bot, &site, &sealed).await {
                Ok(login) => logins.push(login),
                Err(error) => {
                    tracing::error!(error = ?error, %bot, "a bot's saved login could not be read");
                }
            }
        }
        Ok(logins)
    }

    /// Save the login the owner made on a page they handed back.
    /// `cookies_expire_at` is when the site's own cookies end, if they say.
    pub async fn save(
        &self,
        bot: BotId,
        visit: Visit<'_>,
        login: &LoginSecret,
        cookies_expire_at: Option<DateTime<Utc>>,
    ) -> Result<Site> {
        let site = self.access.listed_site(bot, visit).await?;
        let saved_at = Utc::now();
        let longest = saved_at + LOGIN_LIFETIME;
        let login = NewLogin {
            sealed: self.cipher.seal(bot, &site, login).await?,
            site,
            saved_at,
            expires_at: cookies_expire_at.map_or(longest, |at| at.min(longest)),
            revision: visit.revision,
        };
        if self.access.repo.save_login(bot, &login).await? {
            Ok(login.site)
        } else {
            Err(BrowserAccessError::AccessChanged)
        }
    }
}

/// The closest of `sites` that covers `page`.
fn most_specific(sites: Vec<Site>, page: &Site) -> Option<Site> {
    sites
        .into_iter()
        .filter(|site| site.covers(page))
        .max_by_key(|site| site.as_str().len())
}

fn found(found: bool) -> Result<()> {
    if found {
        Ok(())
    } else {
        Err(BrowserAccessError::NotFound)
    }
}

fn is_watching(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_some_and(|last| now - last <= PRESENCE_LIFETIME)
}
