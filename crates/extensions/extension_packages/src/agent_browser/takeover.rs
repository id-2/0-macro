//! The owner uses the browser themselves: asked for by the agent or not, and
//! until they hand it back.
//!
//! The states are those of OpenBot's `computer-control.ts` (MIT, Copyright
//! CopilotKit). All of it is in the session's record, so any instance of a
//! service can answer the owner while another runs the agent's turn.

use super::access::{
    ACCESS_CHANGED, BrowserAccess, OwnerAsk, ROX_HOST, login_of_site, page_host, without_query,
};
use super::impls::AgentBrowser;
use super::port::{
    BrowserHost, IDLE_LIMIT_SECS, LiveScreenLink, PackageError, SESSION_CLOSED, ScreenMode,
};
use super::record::{
    BrowserSessionRecord, ControlState, SessionState, load_session, require_agent_control,
    require_owned, require_running, session_over, update_session, visit,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::time::Duration;
use uuid::Uuid;

/// The longest text an agent asks its owner with.
pub const MAX_INSTRUCTIONS_CHARS: usize = 2_000;

/// How long the owner has to come once asked.
pub const TAKEOVER_LIMIT_SECS: u64 = 30 * 60;

/// How long after asking the owner is reminded, once.
pub const TAKEOVER_REMINDER_SECS: u64 = 15 * 60;

/// The longest the owner may have the browser at a time.
pub const CONTROL_LIMIT_SECS: u64 = 60 * 60;

/// How long the owner may leave it untouched before they lose it.
pub const CONTROL_IDLE_LIMIT_SECS: u64 = 10 * 60;

/// How soon the agent learns that the owner is done. The answer may come
/// through another instance, so the record is read again and again.
const ANSWER_CHECK: Duration = Duration::from_secs(2);

/// How often a session that waits for its owner is kept alive.
const KEEP_ALIVE_EVERY_SECS: u64 = 60;

/// Longer than any call to a runtime lasts, and so than any step.
const LONGEST_STEP_SECS: u64 = 40;

/// A change that came too late: somebody else changed the takeover first.
const TAKEOVER_MOVED_ON: &str = "takeover_moved_on";

/// Where a takeover stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TakeoverStatus {
    /// The owner was asked and has not come.
    Waiting,
    /// The owner has the browser.
    Taken,
    /// They handed it back.
    Completed,
    /// They declined, or gave it back undone.
    Cancelled,
    /// They did not come in time.
    Expired,
    /// The browser closed, or they left it alone too long.
    Interrupted,
}

/// One time the owner uses the browser, from being asked to handing it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Takeover {
    pub id: String,
    /// What the agent asked for; absent when the owner came by themselves.
    pub reason: Option<String>,
    pub status: TakeoverStatus,
    pub created_at_secs: u64,
    /// When the wait, or the owner's time, is up.
    pub expires_at_secs: u64,
    #[serde(default)]
    pub reminded: bool,
    /// What the agent learns once it is completed.
    #[serde(default)]
    pub hand_back: Option<HandBack>,
    /// Fields of a newer release.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// What the agent learns when its owner hands the browser back: where the page
/// is, and nothing that was typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandBack {
    /// The page, without what follows its path.
    pub url: String,
    /// Whether the next session will be signed in too.
    pub login_saved: bool,
}

/// How the owner gives the browser back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HandBackAs {
    /// They did what was asked.
    Done,
    /// They did not, and will not now.
    Cancelled,
}

impl BrowserSessionRecord {
    /// The takeover the agent has to wait for, if there is one.
    #[must_use]
    pub fn active_takeover(&self) -> Option<&Takeover> {
        let open = self.state == SessionState::Ready && self.control == ControlState::User;
        self.takeover.as_ref().filter(|takeover| {
            open && matches!(
                takeover.status,
                TakeoverStatus::Waiting | TakeoverStatus::Taken
            )
        })
    }

    /// Whether the owner has the browser, not merely was asked to take it.
    pub(super) fn is_taken(&self) -> bool {
        self.control == ControlState::User
            && self
                .active_takeover()
                .is_none_or(|takeover| takeover.status == TakeoverStatus::Taken)
    }

    /// End a takeover that is still going on, as one the owner did not end.
    pub(super) fn interrupt_takeover(&mut self) {
        if let Some(takeover) = &mut self.takeover
            && matches!(
                takeover.status,
                TakeoverStatus::Waiting | TakeoverStatus::Taken
            )
        {
            takeover.status = TakeoverStatus::Interrupted;
        }
    }
}

fn control_not_taken() -> PackageError {
    PackageError::new(
        "control_not_taken",
        "take the browser over before using it or handing it back",
    )
}

fn new_takeover(reason: Option<&str>, status: TakeoverStatus, now: u64, lasts: u64) -> Takeover {
    Takeover {
        id: Uuid::now_v7().to_string(),
        reason: reason.map(str::to_owned),
        status,
        created_at_secs: now,
        expires_at_secs: now + lasts,
        reminded: false,
        hand_back: None,
        unknown: Map::new(),
    }
}

impl AgentBrowser {
    /// Ask the owner to take over, for a sign-in, a code or a robot check. The
    /// agent does nothing meanwhile. Asking again before they are done is the
    /// same request; while they have the browser, that is what to wait for.
    pub async fn ask_takeover<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
        caller_session_id: &str,
        browser_session_id: &str,
        reason: &str,
    ) -> Result<Takeover, PackageError> {
        let reason = reason.trim();
        if !(1..=MAX_INSTRUCTIONS_CHARS).contains(&reason.chars().count()) {
            return Err(PackageError::new(
                "invalid_input",
                "instructions must have 1 to 2000 chars",
            ));
        }
        let now = host.now_secs();
        let asked = new_takeover(
            Some(reason),
            TakeoverStatus::Waiting,
            now,
            TAKEOVER_LIMIT_SECS,
        );
        let record = update_session(host, browser_session_id, |record| {
            require_owned(record, caller_session_id)?;
            require_running(record, now)?;
            if record.active_takeover().is_some() {
                return Ok(());
            }
            require_agent_control(record)?;
            record.control = ControlState::User;
            record.takeover = Some(asked.clone());
            Ok(())
        })
        .await?;
        let Some(takeover) = record.takeover.clone() else {
            return Err(control_not_taken());
        };
        if takeover.id != asked.id {
            return Ok(takeover);
        }

        if let Err(error) = Self::notify_owner(access, &record, &takeover, false).await {
            // Nobody would come. Asked again, it is a new request.
            Self::end_takeover(
                host,
                &record.id,
                &takeover,
                TakeoverStatus::Cancelled,
                ControlState::Agent,
            )
            .await?;
            return Err(error);
        }
        Ok(takeover)
    }

    /// How the last takeover ended, for the agent that waits for it; `None`
    /// while it goes on.
    pub async fn takeover_result<H: BrowserHost>(
        host: &H,
        caller_session_id: &str,
        browser_session_id: &str,
    ) -> Result<Option<HandBack>, PackageError> {
        let record = load_session(host, browser_session_id).await?;
        require_owned(&record, caller_session_id)?;
        let Some(takeover) = record.takeover else {
            return Err(control_not_taken());
        };
        let (code, detail) = match takeover.status {
            TakeoverStatus::Waiting | TakeoverStatus::Taken
                if record.state == SessionState::Ready && record.control == ControlState::User =>
            {
                return Ok(None);
            }
            TakeoverStatus::Completed => {
                return Ok(Some(takeover.hand_back.unwrap_or_else(|| HandBack {
                    url: record.current_url,
                    login_saved: false,
                })));
            }
            TakeoverStatus::Cancelled => (
                "takeover_cancelled",
                "the owner did not do it; stop here and tell them what you need",
            ),
            TakeoverStatus::Expired => (
                "takeover_timed_out",
                "the owner did not come in time; stop here and tell them what you need",
            ),
            TakeoverStatus::Interrupted | TakeoverStatus::Waiting | TakeoverStatus::Taken => (
                "takeover_interrupted",
                "the browser closed before the owner was done; stop here and tell them what you \
                 need",
            ),
        };
        Err(PackageError::new(code, detail))
    }

    /// Ask the owner to take over and wait until they are done. When they
    /// don't finish, the browser is closed: they may still be at its screen.
    pub async fn request_takeover<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
        caller_session_id: &str,
        browser_session_id: &str,
        reason: &str,
    ) -> Result<HandBack, PackageError> {
        Self::ask_takeover(host, access, caller_session_id, browser_session_id, reason).await?;

        // Longer than any takeover lasts, in case the browser can't be closed.
        let give_up_at =
            host.now_secs() + TAKEOVER_LIMIT_SECS + CONTROL_LIMIT_SECS + KEEP_ALIVE_EVERY_SECS;
        let mut kept_alive_at = host.now_secs();
        loop {
            let ended = Self::takeover_result(host, caller_session_id, browser_session_id).await?;
            if let Some(hand_back) = ended {
                return Ok(hand_back);
            }
            let now = host.now_secs();
            if now >= give_up_at {
                return Err(PackageError::new(
                    "takeover_interrupted",
                    "the wait for the owner is over; stop here and tell them what you need",
                ));
            }
            if now >= kept_alive_at + KEEP_ALIVE_EVERY_SECS {
                kept_alive_at = now;
                let record = load_session(host, browser_session_id).await?;
                // What fails here is tried again a minute later.
                let _ = Self::watch_takeover(host, access, &record).await;
            }
            host.pause(ANSWER_CHECK).await;
        }
    }

    /// The owner takes the browser, asked to or not. Safe to repeat.
    pub async fn take_over<H: BrowserHost>(
        host: &H,
        browser_session_id: &str,
    ) -> Result<BrowserSessionRecord, PackageError> {
        let now = host.now_secs();
        let own = new_takeover(None, TakeoverStatus::Taken, now, CONTROL_LIMIT_SECS);
        let record = update_session(host, browser_session_id, |record| {
            require_running(record, now)?;
            if record.active_takeover().is_none() {
                record.takeover = Some(own.clone());
            } else if let Some(takeover) = &mut record.takeover
                && takeover.status == TakeoverStatus::Waiting
            {
                takeover.status = TakeoverStatus::Taken;
                takeover.expires_at_secs = now + CONTROL_LIMIT_SECS;
            }
            record.control = ControlState::User;
            Ok(())
        })
        .await?;
        // Starts the clock of their absence, and answers only once no step is
        // being taken.
        let Err(error) = host.owner_idle_secs(browser_session_id).await else {
            return Ok(record);
        };
        // The browser is theirs already and the agent begins nothing new, but a
        // step it had begun may still click. Asked again later than any step
        // lasts, a page that can't answer is theirs all the same.
        let taken_at = record.takeover.as_ref().map_or(now, |takeover| {
            takeover.expires_at_secs.saturating_sub(CONTROL_LIMIT_SECS)
        });
        if error.code != SESSION_CLOSED && now >= taken_at + LONGEST_STEP_SECS {
            return Ok(record);
        }
        Err(Self::after_failure(host, &record, error).await)
    }

    /// The owner gives the browser back to the agent. Only on a page the agent
    /// may be on: anywhere else they keep it, and on Rox itself, or once the
    /// agent's access changed, it is closed. When they are done, their login
    /// there is kept for the next session.
    pub async fn hand_back<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
        browser_session_id: &str,
        given: HandBackAs,
    ) -> Result<HandBack, PackageError> {
        let record = load_session(host, browser_session_id).await?;
        if record.control != ControlState::User {
            return Err(PackageError::new(
                "control_revoked",
                "nobody has taken this browser over",
            ));
        }
        require_running(&record, host.now_secs())?;
        if !record.is_taken() {
            return match given {
                HandBackAs::Done => Err(control_not_taken()),
                // The page is as the agent left it.
                HandBackAs::Cancelled => {
                    let url = record.current_url.clone();
                    Self::return_control(host, &record, given, &url, false).await
                }
            };
        }

        let url = Self::current_url(host, &record).await?;
        let site = async {
            let page = page_host(&url)?;
            let site = access.login_site(visit(&record, &page)).await?;
            Ok::<_, PackageError>((page, site))
        };
        let (page, site) = match site.await {
            Ok(found) => found,
            Err(error) => {
                let never_theirs = matches!(error.code, ROX_HOST | ACCESS_CHANGED);
                if never_theirs || given == HandBackAs::Cancelled {
                    Self::close(host, None, browser_session_id).await?;
                }
                return Err(error);
            }
        };

        let login_saved = match site {
            Some(site) if given == HandBackAs::Done => {
                let saved = async {
                    let login = host.export_login(browser_session_id, &site).await?;
                    access
                        .save_login(visit(&record, &page), &login_of_site(login, &site))
                        .await
                };
                match saved.await {
                    Ok(()) => true,
                    Err(error) if error.code == ACCESS_CHANGED => {
                        Self::close(host, None, browser_session_id).await?;
                        return Err(error);
                    }
                    // The owner is signed in now; only the next session is not.
                    Err(_) => false,
                }
            }
            _ => false,
        };
        Self::return_control(host, &record, given, &url, login_saved).await
    }

    async fn return_control<H: BrowserHost>(
        host: &H,
        before: &BrowserSessionRecord,
        given: HandBackAs,
        url: &str,
        login_saved: bool,
    ) -> Result<HandBack, PackageError> {
        let hand_back = HandBack {
            url: without_query(url).to_owned(),
            login_saved,
        };
        let takeover_id = before.takeover.as_ref().map(|takeover| &takeover.id);
        let now = host.now_secs();
        update_session(host, &before.id, |record| {
            let same = record.takeover.as_ref().map(|takeover| &takeover.id) == takeover_id;
            if record.control != ControlState::User || !same {
                return Err(PackageError::new(
                    "control_revoked",
                    "the takeover ended meanwhile; nothing was done",
                ));
            }
            require_running(record, now)?;
            record.control = ControlState::Agent;
            record.current_url.clone_from(&hand_back.url);
            record.last_activity_secs = now;
            record.expires_at_secs = now + IDLE_LIMIT_SECS;
            if let Some(takeover) = &mut record.takeover {
                takeover.status = match given {
                    HandBackAs::Done => TakeoverStatus::Completed,
                    HandBackAs::Cancelled => TakeoverStatus::Cancelled,
                };
                takeover.hand_back = Some(hand_back.clone());
            }
            Ok(())
        })
        .await?;
        Ok(hand_back)
    }

    /// Make a link to a session's live screen, for its authenticated owner
    /// only. They use the screen once they have taken over, and look at it at
    /// any time.
    pub async fn live_screen<H: BrowserHost>(
        host: &H,
        browser_session_id: &str,
        mode: ScreenMode,
    ) -> Result<LiveScreenLink, PackageError> {
        let record = load_session(host, browser_session_id).await?;
        require_running(&record, host.now_secs())?;
        if mode == ScreenMode::Control && !record.is_taken() {
            return Err(control_not_taken());
        }
        match host.live_screen(browser_session_id, mode).await {
            Ok(link) => Ok(link),
            Err(error) => Err(Self::after_failure(host, &record, error).await),
        }
    }

    /// Keep every session that waits for its owner, or is held by them, within
    /// its limits, and close those that were unused too long. Returns how many
    /// were closed. One that fails holds back none of the others; its error is
    /// returned after.
    pub async fn supervise<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
    ) -> Result<usize, PackageError> {
        let mut closed = 0;
        let mut failed = None;
        for record in Self::records(host).await? {
            match Self::watch_takeover(host, access, &record).await {
                Ok(true) => closed += 1,
                Ok(false) => {}
                Err(error) => failed = Some(error),
            }
        }
        closed += Self::reconcile(host).await?;
        failed.map_or(Ok(closed), Err)
    }

    /// One look at a takeover: end it when its time is up, else keep the
    /// session alive and remind the owner. Returns whether it was ended.
    async fn watch_takeover<H: BrowserHost, A: BrowserAccess>(
        host: &H,
        access: &A,
        record: &BrowserSessionRecord,
    ) -> Result<bool, PackageError> {
        let Some(takeover) = record.active_takeover() else {
            return Ok(false);
        };
        let now = host.now_secs();
        let waiting = takeover.status == TakeoverStatus::Waiting;
        let over = if now >= takeover.expires_at_secs {
            true
        } else if waiting {
            false
        } else {
            // A page that can't answer now is asked again next time.
            host.owner_idle_secs(&record.id)
                .await
                .is_ok_and(|idle| idle >= CONTROL_IDLE_LIMIT_SECS)
        };
        if over {
            let status = if waiting {
                TakeoverStatus::Expired
            } else {
                TakeoverStatus::Interrupted
            };
            let ended =
                Self::end_takeover(host, &record.id, takeover, status, ControlState::Revoked).await;
            return match ended {
                // They may still be at the screen, so nobody goes on in it.
                Ok(()) => Self::close(host, None, &record.id).await.map(|_| true),
                Err(error) if error.code == TAKEOVER_MOVED_ON => Ok(false),
                Err(error) => Err(error),
            };
        }

        match Self::keep_alive(host, &record.id).await {
            Ok(()) => {}
            // The runtime had closed it, and now its record says so.
            Err(error) if error == session_over() => return Ok(true),
            Err(error) => return Err(error),
        }
        let due = now >= takeover.created_at_secs + TAKEOVER_REMINDER_SECS;
        if waiting && due && !takeover.reminded {
            // Noted before it is sent: twice is worse than never here.
            let noted = update_session(host, &record.id, |current| match &mut current.takeover {
                Some(current)
                    if current.id == takeover.id
                        && current.status == TakeoverStatus::Waiting
                        && !current.reminded =>
                {
                    current.reminded = true;
                    Ok(())
                }
                _ => Err(moved_on()),
            })
            .await;
            match noted {
                Ok(_) => Self::notify_owner(access, record, takeover, true).await?,
                Err(error) if error.code == TAKEOVER_MOVED_ON => {}
                Err(error) => return Err(error),
            }
        }
        Ok(false)
    }

    /// End `takeover` as `status`, unless it changed since it was read.
    async fn end_takeover<H: BrowserHost>(
        host: &H,
        browser_session_id: &str,
        takeover: &Takeover,
        status: TakeoverStatus,
        control: ControlState,
    ) -> Result<(), PackageError> {
        update_session(host, browser_session_id, |record| {
            let Some(current) = &mut record.takeover else {
                return Err(moved_on());
            };
            if current.id != takeover.id || current.status != takeover.status {
                return Err(moved_on());
            }
            current.status = status;
            record.control = control;
            Ok(())
        })
        .await
        .map(drop)
    }

    async fn notify_owner<A: BrowserAccess>(
        access: &A,
        record: &BrowserSessionRecord,
        takeover: &Takeover,
        reminder: bool,
    ) -> Result<(), PackageError> {
        let page = page_host(&record.current_url).unwrap_or_default();
        let ask = OwnerAsk {
            request_id: &takeover.id,
            reason: takeover.reason.as_deref().unwrap_or_default(),
            reminder,
        };
        access.ask_owner(visit(record, &page), ask).await
    }
}

fn moved_on() -> PackageError {
    PackageError::new(TAKEOVER_MOVED_ON, "the takeover changed meanwhile")
}
