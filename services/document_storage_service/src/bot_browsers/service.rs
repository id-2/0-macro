//! The browsers of personal bots: opening one within the owner's daily limit,
//! the bot's steps, the owner's turn in it, and keeping all of it within its
//! limits and paid for.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use ai_usage_core::{BotSessions as _, RoutineUsage};
use anyhow::Context;
use async_trait::async_trait;
use bot_id::BotId;
use bots_core::{
    action_modes::models::Caller,
    browser_access::{
        BrowserAccess, BrowserAccessError, BrowserLogins,
        models::Site,
        ports::{BrowserNotices, OpenBrowsers},
    },
    browser_screens::{
        BotBrowserHandBack, BotBrowserRequest, BotBrowserRequestStatus, BotBrowserScreenMode,
        BotBrowserSession, BotBrowserState, BrowserControl, BrowserScreenError, ScreenAddress,
    },
};
use bots_outbound::{
    browser_access::PgBrowserAccess,
    browser_sessions::{NewBrowser, PgBrowserSessions, RequestEnd, WaitingRequest},
};
use extension_packages::agent_browser::{
    ACCESS_CHANGED, AgentBrowser, BrowserRuntime, BrowserSessionRecord, BrowserSessionView,
    HandBackAs, HostedBrowser, OWNER_AWAY, PackageError, REVISION_CONFLICT, ROX_HOST,
    SESSION_CLOSED, ScreenMode, SessionState, TakeoverStatus, ViewState, page_host,
};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::bot_limits::BotLimitKeeper;
use scheduled_action_outbound::PgBotSessions;
use serde_json::Value;
use sqlx::PgPool;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::charges::charge_until;
use super::storage::BotBrowserStorage;
use crate::extensions_runtime::BotBrowser;

/// How often open browsers are looked after.
const LOOK_AFTER_EVERY: Duration = Duration::from_secs(30);

/// The time set aside for a browser when it opens, which is also the longest
/// it is open: work, half an hour of waiting for the owner, and their hour.
const LONGEST_HOURS: i64 = 3;

/// How much time an open browser gathers before it is charged, so that a long
/// one doesn't fill the owner's usage with tiny entries.
const CHARGED_EVERY_SECS: u64 = 10 * 60;

/// The names of the services an owner connected. Object-safe: the service holds
/// it erased.
#[async_trait]
pub(super) trait ConnectedServices: Send + Sync + 'static {
    async fn of(&self, owner: &RoxUserIdStr<'static>) -> anyhow::Result<Vec<String>>;
}

/// A bot at work in an agent session.
#[derive(Clone, Copy, Debug)]
pub(super) struct WorkingBot {
    pub(super) bot: BotId,
    pub(super) agent_session: Uuid,
    /// The run it carries out; `None` in a conversation.
    pub(super) run: Option<RoutineUsage>,
    /// Whether the owner's daily limit admitted that run.
    pub(super) held_to_limit: bool,
}

/// What a bot's step in its browser came to.
#[derive(Debug, PartialEq)]
pub(super) enum StepEnd {
    /// It was taken; this is the answer.
    Done(Value),
    /// It was not, for the reason the bot reads.
    Refused(String),
    /// The owner has to be done first.
    WaitsForOwner,
    /// The owner has to watch first. Holds the browser, when it was opened for
    /// this.
    WaitsToBeWatched(Option<Value>),
}

/// See the module.
pub(crate) struct BotBrowserService<R> {
    pub(super) runtime: Arc<R>,
    pub(super) db: PgPool,
    pub(super) store: PgBrowserSessions,
    pub(super) access: Arc<BrowserAccess<PgBrowserAccess>>,
    pub(super) logins: BrowserLogins<PgBrowserAccess>,
    pub(super) notices: Arc<dyn BrowserNotices>,
    pub(super) services: Arc<dyn ConnectedServices>,
    pub(super) sessions: PgBotSessions,
    pub(super) limits: Arc<BotLimitKeeper>,
    pub(super) price_per_hour_micros: i64,
}

fn report(error: impl std::fmt::Display) -> Report {
    rootcause::report!("{error}").into_dynamic()
}

/// The package's refusal, as the bot reads it: a code to decide by, and why.
fn refusal(error: &PackageError) -> StepEnd {
    StepEnd::Refused(format!("{}: {}", error.code, error.detail))
}

impl<R: BrowserRuntime + 'static> BotBrowserService<R> {
    pub(super) fn host(
        &self,
        bot: BotId,
        announced: Option<Uuid>,
    ) -> HostedBrowser<BotBrowserStorage, R> {
        HostedBrowser {
            storage: BotBrowserStorage {
                store: self.store.clone(),
                bot,
                announced,
            },
            runtime: Arc::clone(&self.runtime),
        }
    }

    fn rules(&self, bot: BotId, connected_services: Vec<String>) -> BotBrowser<PgBrowserAccess> {
        BotBrowser {
            bot,
            access: Arc::clone(&self.access),
            logins: self.logins.clone(),
            notices: Arc::clone(&self.notices),
            connected_services,
        }
    }

    /// The personal bot of `user` that `agent_session` runs, if it runs one.
    pub(super) async fn working_bot(
        &self,
        user: &RoxUserIdStr<'static>,
        agent_session: Uuid,
    ) -> anyhow::Result<Option<WorkingBot>> {
        let Some(session) = self.sessions.find(agent_session).await? else {
            return Ok(None);
        };
        let bot = BotId::new_from_uuid(session.bot_id);
        let program = Caller {
            user: user.clone(),
            is_program: true,
        };
        match self.access.admit(&program, bot, false).await {
            Ok(()) => Ok(Some(WorkingBot {
                bot,
                agent_session,
                run: session.running,
                held_to_limit: session.held_to_limit,
            })),
            Err(BrowserAccessError::NotFound) => Ok(None),
            Err(error) => Err(error).context("could not read a bot's browser access"),
        }
    }

    /// The sites a browser of `bot` may open now; `None` while the bot may
    /// open none, as when it is paused.
    pub(super) async fn sites(&self, bot: BotId) -> anyhow::Result<Option<Vec<Site>>> {
        match self.access.for_new_session(bot).await {
            Ok(access) => Ok(Some(access.sites)),
            Err(BrowserAccessError::Paused | BrowserAccessError::NotFound) => Ok(None),
            Err(error) => Err(error).context("could not read a bot's sites"),
        }
    }

    /// Take the step `tool` of `working` with `input`.
    pub(super) async fn step(
        &self,
        user: &RoxUserIdStr<'static>,
        working: WorkingBot,
        tool: &str,
        input: &Value,
    ) -> anyhow::Result<StepEnd> {
        let address = input.get("url").and_then(Value::as_str);
        if let (Some(address), Some(_)) = (address, working.run)
            && let Some(site) = self.site_to_sign_in_to(working.bot, address).await?
        {
            return Ok(StepEnd::Refused(format!(
                "login_needed: your owner has to sign in to {} first, and was told. Don't open \
                 it; finish what doesn't need it, then end your turn.",
                site.as_str()
            )));
        }

        let connected = self.services.of(user).await?;
        let rules = self.rules(working.bot, connected);
        let caller = working.agent_session.to_string();
        if tool == "browser-open" {
            return self.open(user, working, &rules, &caller, input).await;
        }

        let host = self.host(working.bot, None);
        let session = input
            .get("browserSessionId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if tool == "browser-request-takeover" {
            let reason = input
                .get("instructions")
                .and_then(Value::as_str)
                .unwrap_or_default()
                // Postgres can't hold it.
                .replace('\0', " ");
            let asked = AgentBrowser::ask_takeover(&host, &rules, &caller, session, &reason).await;
            return match asked {
                Ok(_) => {
                    let waits = self.wait_for_owner(working.bot, session).await?;
                    anyhow::ensure!(waits, "a takeover was asked for and nothing waits for it");
                    Ok(StepEnd::WaitsForOwner)
                }
                Err(error) => Ok(refusal(&error)),
            };
        }

        match AgentBrowser::dispatch_tool(&host, &rules, tool, &caller, input).await {
            Ok(answer) => {
                if tool == "browser-close" {
                    self.settle_quietly(working.bot).await;
                }
                Ok(StepEnd::Done(answer))
            }
            Err(error) if error.code == OWNER_AWAY => {
                let page = match address {
                    Some(address) => address.to_owned(),
                    // Where a step led.
                    None => match host.current_url(session).await {
                        Ok(page) => page,
                        Err(_) => return Ok(refusal(&error)),
                    },
                };
                self.wait_to_be_watched(working.bot, session, &page).await?;
                Ok(StepEnd::WaitsToBeWatched(None))
            }
            Err(error) => {
                // The owner took the browser: the bot goes on once they are
                // done.
                let taken = error.code == "control_revoked"
                    && self.wait_for_owner(working.bot, session).await?;
                Ok(if taken {
                    StepEnd::WaitsForOwner
                } else {
                    refusal(&error)
                })
            }
        }
    }

    /// The listed site of `address`, when the bot waits for a sign-in there.
    async fn site_to_sign_in_to(&self, bot: BotId, address: &str) -> anyhow::Result<Option<Site>> {
        let Ok(page) = page_host(address) else {
            return Ok(None);
        };
        // A page off the list is refused when it is opened.
        let Ok(site) = self.access.site_covering(bot, &page).await else {
            return Ok(None);
        };
        let held = self
            .store
            .needs_login(bot, &site)
            .await
            .map_err(|error| anyhow::anyhow!("could not read a bot's sign-ins: {error}"))?;
        Ok(held.then_some(site))
    }

    /// Open a browser once its time is set aside.
    async fn open(
        &self,
        user: &RoxUserIdStr<'static>,
        working: WorkingBot,
        rules: &BotBrowser<PgBrowserAccess>,
        caller: &str,
        input: &Value,
    ) -> anyhow::Result<StepEnd> {
        let stored = |error: Report| anyhow::anyhow!("could not store a bot's browser: {error}");
        let run = working.run.filter(|_| working.held_to_limit);
        let new = NewBrowser {
            bot: working.bot,
            owner: user,
            agent_session: working.agent_session,
            run,
            price_per_hour_micros: self.price_per_hour_micros,
        };
        let mut announced = self.store.announce(new).await.map_err(stored)?;
        if announced.is_none() {
            // The last one may be over, and only not closed or paid for yet.
            let expired = AgentBrowser::reconcile(&self.host(working.bot, None)).await;
            if let Err(error) = expired {
                tracing::warn!(?error, bot = %working.bot, "an expired browser wasn't closed yet");
            }
            self.settle_quietly(working.bot).await;
            announced = self.store.announce(new).await.map_err(stored)?;
        }
        let Some(announced) = announced else {
            let open = self
                .store
                .open_in(working.bot, working.agent_session)
                .await
                .map_err(stored)?;
            return Ok(StepEnd::Refused(match open {
                Some(open) => format!(
                    "browser_open: you have browser {open} open already. Go on in it with \
                     browser-read, or close it first."
                ),
                None => "browser_open: a browser is being opened for you already. Wait for that \
                         call."
                    .to_owned(),
            }));
        };
        let longest = self.price_per_hour_micros.saturating_mul(LONGEST_HOURS);
        let admitted = self
            .limits
            .admit_browser(announced, run.and_then(|run| run.run_id), longest)
            .await;
        if let Err(error) = admitted {
            self.store
                .forget_unopened(announced)
                .await
                .map_err(stored)?;
            return Ok(StepEnd::Refused(format!("limit_reached: {error}")));
        }

        let host = self.host(working.bot, Some(announced));
        let opened = AgentBrowser::dispatch_tool(&host, rules, "browser-open", caller, input).await;
        match opened {
            // Blank, until the owner watches.
            Ok(answer) if answer["waitingForOwner"] == true => {
                let session = answer["id"].as_str().unwrap_or_default();
                let page = input["url"].as_str().unwrap_or_default();
                self.wait_to_be_watched(working.bot, session, page).await?;
                Ok(StepEnd::WaitsToBeWatched(Some(answer)))
            }
            Ok(answer) => Ok(StepEnd::Done(answer)),
            Err(error) => {
                // Changes nothing when it did open and was closed again.
                self.store
                    .forget_unopened(announced)
                    .await
                    .map_err(stored)?;
                Ok(refusal(&error))
            }
        }
    }

    /// Record that the bot waits until its owner is done in `session`; `false`
    /// when they aren't asked to use it and don't.
    async fn wait_for_owner(&self, bot: BotId, session: &str) -> anyhow::Result<bool> {
        let stored = |error: Report| anyhow::anyhow!("could not store a bot's request: {error}");
        let Some(found) = self.store.record(bot, session).await.map_err(stored)? else {
            return Ok(false);
        };
        let record: BrowserSessionRecord =
            serde_json::from_value(found.record).context("a browser record is unreadable")?;
        let Some(takeover) = record.active_takeover() else {
            return Ok(false);
        };
        let Ok(page) = page_host(&record.current_url) else {
            return Ok(false);
        };
        let site = self.access.site_covering(bot, &page).await?;
        self.store
            .asked(bot, session, &takeover.id, &site)
            .await
            .map_err(stored)?;
        Ok(true)
    }

    /// Record that the bot waits until its owner watches `session`, to go to
    /// `address`. They were told when the step was refused.
    async fn wait_to_be_watched(
        &self,
        bot: BotId,
        session: &str,
        address: &str,
    ) -> anyhow::Result<()> {
        let page = page_host(address)
            .map_err(|error| anyhow::anyhow!("no page to watch: {}", error.detail))?;
        let site = self.access.site_covering(bot, &page).await?;
        self.store
            .waits_to_be_watched(bot, session, &site)
            .await
            .map_err(|error| anyhow::anyhow!("could not store a bot's request: {error}"))
    }

    /// How the wait for the owner to watch `session` ended; `None` while it
    /// goes on. Nobody watching for as long as a browser may be idle closes it.
    async fn watching(&self, bot: BotId, session: &str) -> anyhow::Result<Option<RequestEnd>> {
        let found = self
            .store
            .record(bot, session)
            .await
            .map_err(|error| anyhow::anyhow!("could not read a bot's browser: {error}"))?;
        let record: Option<BrowserSessionRecord> = found
            .map(|found| serde_json::from_value(found.record))
            .transpose()
            .context("a browser record is unreadable")?;
        if record.is_none_or(|record| record.state != SessionState::Ready) {
            return Ok(Some(RequestEnd::Interrupted));
        }
        let watched = self.access.is_watched(bot, session).await?;
        Ok(watched.then_some(RequestEnd::Completed))
    }

    /// End the requests whose takeover is over or whose owner watches. One that
    /// fails holds back none of the others; the first error is returned after.
    async fn settle_requests(&self, bot: BotId) -> anyhow::Result<()> {
        let waiting = self
            .store
            .waiting(bot)
            .await
            .map_err(|error| anyhow::anyhow!("could not read what a bot waits for: {error}"))?;
        let mut done: Vec<anyhow::Result<()>> = Vec::new();
        for request in waiting {
            done.push(self.settle_request(bot, &request).await);
        }
        done.into_iter().collect()
    }

    /// End `request` if its takeover is over or its owner watches, and tell the
    /// owner when they didn't come for it.
    async fn settle_request(&self, bot: BotId, request: &WaitingRequest) -> anyhow::Result<()> {
        let stored = |error: Report| anyhow::anyhow!("could not settle a bot's request: {error}");
        if request.is_to_watch() {
            if let Some(end) = self.watching(bot, &request.browser_session).await? {
                self.store
                    .end_request(bot, request, end)
                    .await
                    .map_err(stored)?;
            }
            return Ok(());
        }
        let host = self.host(bot, None);
        let caller = request.agent_session.to_string();
        let result = AgentBrowser::takeover_result(&host, &caller, &request.browser_session).await;
        let end = match result {
            Ok(None) => return Ok(()),
            Ok(Some(_)) => RequestEnd::Completed,
            Err(error) => match error.code {
                "takeover_cancelled" => RequestEnd::Cancelled,
                "takeover_timed_out" => RequestEnd::Expired,
                "takeover_interrupted" | "control_not_taken" | "not_found" => {
                    RequestEnd::Interrupted
                }
                code => anyhow::bail!("could not read how a takeover ended: {code}"),
            },
        };
        if end == RequestEnd::Completed {
            self.store
                .signed_in(bot, &request.site)
                .await
                .map_err(stored)?;
        }
        let ended = self
            .store
            .end_request(bot, request, end)
            .await
            .map_err(stored)?;
        if ended && end == RequestEnd::Expired {
            self.access
                .say_sign_in_needed(
                    self.notices.as_ref(),
                    bot,
                    &request.site,
                    &request.browser_session,
                )
                .await?;
        }
        Ok(())
    }

    /// Record the time of `bot`'s browsers, and finish those that are closed.
    /// One that fails is tried again next time and holds back none of the
    /// others; the first error is returned after.
    async fn charge(&self, bot: BotId) -> anyhow::Result<()> {
        let package = |error: PackageError| anyhow::anyhow!("{}: {}", error.code, error.detail);
        let host = self.host(bot, None);
        // Read before the time: one that closes in between is finished next
        // time, once its last seconds are charged.
        let sessions = AgentBrowser::session_summary(&host)
            .await
            .map_err(package)?;
        let usage = AgentBrowser::usage_to_charge(&host)
            .await
            .map_err(package)?;
        let mut done: Vec<anyhow::Result<()>> = Vec::new();
        let mut unpaid = HashSet::new();
        for used in &usage {
            if !used.closed && used.to_secs - used.from_secs < CHARGED_EVERY_SECS {
                continue;
            }
            let id = used.browser_session_id.as_str();
            if let Err(error) = charge_until(&self.db, bot, id, used.to_secs).await {
                unpaid.insert(id);
                done.push(Err(error));
                continue;
            }
            let marked = AgentBrowser::mark_charged(&host, used).await;
            done.push(marked.map_err(package));
        }

        for (session, state) in &sessions {
            if *state == SessionState::Closed && !unpaid.contains(session.as_str()) {
                let finished = self.store.finish(bot, session).await;
                done.push(
                    finished.map_err(|error| {
                        anyhow::anyhow!("could not finish a bot's browser: {error}")
                    }),
                );
            }
        }
        done.into_iter().collect()
    }

    /// Settle what just changed without failing it: the next look does it
    /// otherwise.
    async fn settle_quietly(&self, bot: BotId) {
        if let Err(error) = self.settle_requests(bot).await {
            tracing::warn!(?error, %bot, "a browser request wasn't settled yet");
        }
        if let Err(error) = self.charge(bot).await {
            tracing::warn!(?error, %bot, "a bot's browser time wasn't charged yet");
        }
    }

    /// Look after `bot`'s browsers once. Nothing that fails keeps the rest from
    /// being done, least of all settling and charging what did end; the first
    /// error is returned after.
    pub(super) async fn look_after_bot(&self, bot: BotId) -> anyhow::Result<()> {
        let package = |error: PackageError| anyhow::anyhow!("{}: {}", error.code, error.detail);
        let stored = |error: Report| anyhow::anyhow!("could not read a bot's browsers: {error}");
        let host = self.host(bot, None);
        let mut done: Vec<anyhow::Result<()>> = Vec::new();

        match self.sites(bot).await {
            Ok(Some(_)) => {}
            // Paused or deleted.
            Ok(None) => done.push(
                AgentBrowser::on_disable(&host)
                    .await
                    .map(drop)
                    .map_err(package),
            ),
            Err(error) => done.push(Err(error)),
        }
        let now = chrono::Utc::now();
        match self.store.out_of_time(bot, now).await {
            Ok(spent) => {
                for session in spent {
                    let closed = AgentBrowser::close(&host, None, &session).await;
                    done.push(closed.map(drop).map_err(package));
                }
            }
            Err(error) => done.push(Err(stored(error))),
        }
        // The owner may take longer to approve a step than an unused browser
        // stays open. The time set aside for it is still the most it gets.
        match self.store.awaiting_approval(bot, now).await {
            Ok(waiting) => {
                for session in waiting {
                    match AgentBrowser::keep_alive(&host, &session).await {
                        // Closed above, or by its runtime.
                        Err(error) if error.code == "session_stopped_or_expired" => {}
                        kept => done.push(kept.map_err(package)),
                    }
                }
            }
            Err(error) => done.push(Err(stored(error))),
        }
        let looked_after = AgentBrowser::supervise(&host, &self.rules(bot, Vec::new())).await;
        done.push(looked_after.map(drop).map_err(package));

        done.push(self.settle_requests(bot).await);
        done.push(self.charge(bot).await);
        done.into_iter().collect()
    }

    /// Look after every bot's browsers once. One that fails holds back none of
    /// the others.
    pub(super) async fn look_after_all(&self) -> anyhow::Result<()> {
        let stored = |error: Report| anyhow::anyhow!("could not read bots' browsers: {error}");
        for bot in self.store.bots_with_browsers().await.map_err(stored)? {
            if let Err(error) = self.look_after_bot(bot).await {
                tracing::warn!(?error, %bot, "could not look after a bot's browsers");
            }
        }
        self.store.sweep(chrono::Utc::now()).await.map_err(stored)
    }

    /// Look after the browsers until the service shuts down. Several instances
    /// may do it at once.
    pub(crate) async fn look_after(self: Arc<Self>, cancellation: CancellationToken) {
        let mut interval = tokio::time::interval(LOOK_AFTER_EVERY);
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                () = cancellation.cancelled() => return,
                _ = interval.tick() => {}
            }
            if let Err(error) = self.look_after_all().await {
                tracing::warn!(?error, "looking after bots' browsers failed");
            }
        }
    }
}

#[async_trait]
impl<R: BrowserRuntime + 'static> OpenBrowsers for BotBrowserService<R> {
    async fn close_all(&self, bot: BotId) -> Result<(), Report> {
        let closed = AgentBrowser::on_disable(&self.host(bot, None)).await;
        // Those that did close are settled and charged whether all did or not.
        // One without sites tells nobody anything, so this only ends requests.
        let settled = self.settle_requests(bot).await;
        let charged = self.charge(bot).await;
        closed.map_err(|error| report(format!("{}: {}", error.code, error.detail)))?;
        settled
            .and(charged)
            .map_err(|error| report(format!("{error:#}")))
    }
}

/// The package's refusal, as the owner's app is told.
fn screen_error(error: PackageError) -> BrowserScreenError {
    match error.code {
        "not_found" => BrowserScreenError::NotFound,
        "session_stopped_or_expired" | SESSION_CLOSED => BrowserScreenError::Closed,
        "control_not_taken" => BrowserScreenError::NotTaken,
        "control_revoked" | REVISION_CONFLICT => BrowserScreenError::Changed,
        "host_not_allowed" => BrowserScreenError::PageNotListed,
        ROX_HOST | ACCESS_CHANGED | "bot_paused" => BrowserScreenError::Refused,
        // A page that is just being replaced can't answer either.
        "browser_busy" | "browser_unavailable" | "page_timeout" | "page_failed" => {
            BrowserScreenError::Unavailable
        }
        code => BrowserScreenError::Internal(report(format!("{code}: {}", error.detail))),
    }
}

fn shown(view: BrowserSessionView) -> BotBrowserSession {
    BotBrowserSession {
        id: view.id,
        host: view.host,
        url: view.url,
        tab: view.tab,
        opened_at: view.opened_at,
        state: match view.state {
            ViewState::Working => BotBrowserState::Working,
            ViewState::Waiting => BotBrowserState::Waiting,
            ViewState::Taken => BotBrowserState::Taken,
        },
        request: view.request.map(|request| BotBrowserRequest {
            id: request.id,
            reason: request.reason,
            status: match request.status {
                TakeoverStatus::Waiting => BotBrowserRequestStatus::Waiting,
                TakeoverStatus::Taken => BotBrowserRequestStatus::Taken,
                TakeoverStatus::Completed => BotBrowserRequestStatus::Completed,
                TakeoverStatus::Cancelled => BotBrowserRequestStatus::Cancelled,
                TakeoverStatus::Expired => BotBrowserRequestStatus::Expired,
                TakeoverStatus::Interrupted => BotBrowserRequestStatus::Interrupted,
            },
            created_at: request.created_at,
            expires_at: request.expires_at,
        }),
    }
}

#[async_trait]
impl<R: BrowserRuntime + 'static> BrowserControl for BotBrowserService<R> {
    async fn current(&self, bot: BotId) -> Result<Option<BotBrowserSession>, BrowserScreenError> {
        AgentBrowser::current_session(&self.host(bot, None))
            .await
            .map(|view| view.map(shown))
            .map_err(screen_error)
    }

    async fn screen(
        &self,
        bot: BotId,
        session: &str,
        mode: BotBrowserScreenMode,
    ) -> Result<ScreenAddress, BrowserScreenError> {
        let mode = match mode {
            BotBrowserScreenMode::View => ScreenMode::View,
            BotBrowserScreenMode::Control => ScreenMode::Control,
        };
        AgentBrowser::live_screen(&self.host(bot, None), session, mode)
            .await
            .map(|link| ScreenAddress::new(link.into_secret_url()))
            .map_err(screen_error)
    }

    async fn take_over(&self, bot: BotId, session: &str) -> Result<(), BrowserScreenError> {
        AgentBrowser::take_over(&self.host(bot, None), session)
            .await
            .map(drop)
            .map_err(screen_error)
    }

    async fn hand_back(
        &self,
        bot: BotId,
        session: &str,
        given: BotBrowserHandBack,
    ) -> Result<(), BrowserScreenError> {
        let given = match given {
            BotBrowserHandBack::Done => HandBackAs::Done,
            BotBrowserHandBack::Cancelled => HandBackAs::Cancelled,
        };
        let rules = self.rules(bot, Vec::new());
        let handed = AgentBrowser::hand_back(&self.host(bot, None), &rules, session, given).await;
        if let (Ok(handed), HandBackAs::Done) = (&handed, given)
            && let Ok(page) = page_host(&handed.url)
            && let Ok(site) = self.access.site_covering(bot, &page).await
        {
            self.store
                .signed_in(bot, &site)
                .await
                .map_err(BrowserScreenError::Internal)?;
        }
        // Also after a refusal: it may have closed the browser.
        self.settle_quietly(bot).await;
        handed.map(drop).map_err(screen_error)
    }

    async fn close(&self, bot: BotId, session: &str) -> Result<(), BrowserScreenError> {
        AgentBrowser::close(&self.host(bot, None), None, session)
            .await
            .map_err(screen_error)?;
        self.settle_quietly(bot).await;
        Ok(())
    }
}
