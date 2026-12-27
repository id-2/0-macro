//! What browser access needs from outside.

use super::models::{AddedSite, BotLogin, BotSite, CurrentAccess, LoginSecret, SealedLogin, Site};
use async_trait::async_trait;
use bot_id::BotId;
use chrono::{DateTime, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;

/// A login about to be stored.
#[derive(Clone, Debug)]
pub struct NewLogin {
    /// The listed site it is for.
    pub site: Site,
    /// The login, encrypted for this bot and site.
    pub sealed: SealedLogin,
    /// When the owner signed in.
    pub saved_at: DateTime<Utc>,
    /// When it stops being used.
    pub expires_at: DateTime<Utc>,
    /// The revision its browser was opened at.
    pub revision: i64,
}

/// Stored sites, logins and signs of the owner's presence. Every read is of
/// the present: nothing is cached, so a removed site stops the next step.
pub trait BrowserAccessRepo: Send + Sync + 'static {
    /// What `bot` may do now, or `None` when it is no live personal bot.
    fn access(
        &self,
        bot: BotId,
    ) -> impl Future<Output = Result<Option<CurrentAccess>, Report>> + Send;

    /// The sites of `bot`, by name.
    fn sites(&self, bot: BotId) -> impl Future<Output = Result<Vec<BotSite>, Report>> + Send;

    /// Put `site` on the list of `bot`, which holds at most `limit`.
    fn add_site(
        &self,
        bot: BotId,
        site: &Site,
        by: &RoxUserIdStr<'static>,
        limit: u16,
    ) -> impl Future<Output = Result<AddedSite, Report>> + Send;

    /// Take `site` off the list, with its login, and raise the revision;
    /// whether it was there.
    fn remove_site(
        &self,
        bot: BotId,
        site: &Site,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// The logins of `bot` that are good at `now`, by site.
    fn logins(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<BotLogin>, Report>> + Send;

    /// Delete the login of `bot` for `site` and raise the revision; whether
    /// there was one.
    fn revoke_login(
        &self,
        bot: BotId,
        site: &Site,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// Store a login in place of the one before. `false`, and nothing stored,
    /// when the revision moved on, the site is off the list or the bot is
    /// deleted.
    fn save_login(
        &self,
        bot: BotId,
        login: &NewLogin,
    ) -> impl Future<Output = Result<bool, Report>> + Send;

    /// The encrypted logins of `bot`. Those past their time are deleted first.
    fn sealed_logins(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<(Site, SealedLogin)>, Report>> + Send;

    /// Record that the owner has the screen of `browser_session` open.
    fn record_presence(
        &self,
        bot: BotId,
        browser_session: &str,
        at: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), Report>> + Send;

    /// When the owner last had the screen of `browser_session` open.
    fn last_presence(
        &self,
        bot: BotId,
        browser_session: &str,
    ) -> impl Future<Output = Result<Option<DateTime<Utc>>, Report>> + Send;

    /// Remove everything kept for `bot`. Safe to repeat.
    fn delete_all_for_bot(&self, bot: BotId) -> impl Future<Output = Result<(), Report>> + Send;
}

/// Encrypts logins. A login is bound to its bot and site: one moved to another
/// row does not open. Object-safe: services hold it erased.
#[async_trait]
pub trait LoginCipher: Send + Sync + 'static {
    /// Encrypt the login of `bot` for `site`.
    async fn seal(
        &self,
        bot: BotId,
        site: &Site,
        login: &LoginSecret,
    ) -> Result<SealedLogin, Report>;

    /// Decrypt what [`Self::seal`] gave for the same bot and site.
    async fn open(
        &self,
        bot: BotId,
        site: &Site,
        sealed: &SealedLogin,
    ) -> Result<LoginSecret, Report>;
}

/// Tells an owner their bot waits for them. Object-safe: services hold it
/// erased.
#[async_trait]
pub trait BrowserNotices: Send + Sync + 'static {
    /// `bot` is ready to start on `site` as soon as `owner` opens the screen
    /// of `browser_session`.
    async fn ready_to_start(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<(), Report>;

    /// `bot` asks `owner` to take its browser over on `site`.
    async fn takeover_wanted(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        ask: TakeoverAsk<'_>,
    ) -> Result<(), Report>;

    /// `owner` didn't come in time, so `bot` can't work on `site` by itself
    /// until they sign in.
    async fn sign_in_needed(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        site: &Site,
        browser_session: &str,
    ) -> Result<(), Report>;
}

/// What a bot asks its owner to do in its browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TakeoverAsk<'a> {
    /// The browser.
    pub browser_session: &'a str,
    /// Names the request; the same in its reminder.
    pub request_id: &'a str,
    /// What to do, in the bot's words.
    pub reason: &'a str,
    /// Whether they were asked before and have not come.
    pub reminder: bool,
}

/// The browsers bots have open. Object-safe: services hold it erased.
#[async_trait]
pub trait OpenBrowsers: Send + Sync + 'static {
    /// Close every browser of `bot`. Safe to repeat.
    async fn close_all(&self, bot: BotId) -> Result<(), Report>;
}
