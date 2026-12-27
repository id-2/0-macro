//! What the owner's app is told about a session.

use super::access::{page_host, without_query};
use super::impls::AgentBrowser;
use super::port::{BrowserHost, PackageError};
use super::record::{BrowserSessionRecord, ControlState, SessionState, is_expired};
use super::takeover::TakeoverStatus;
use chrono::{DateTime, Utc};
use serde::Serialize;

/// Who has the browser, for the owner's app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewState {
    /// The bot, or nobody.
    Working,
    /// The bot waits for its owner to take over.
    Waiting,
    /// The owner.
    Taken,
}

/// What the bot asks of its owner, or last asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeoverView {
    pub id: String,
    pub reason: String,
    pub status: TakeoverStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// An open session as its owner sees it. Holds no link to its screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSessionView {
    pub id: String,
    pub host: Option<String>,
    /// The page, without what follows its path.
    pub url: Option<String>,
    /// Another one once another tab is on screen, as when a sign-in opens in a
    /// window of its own: a link to the live screen shows one tab. Absent when
    /// the runtime does not say. It names or opens nothing.
    pub tab: Option<String>,
    pub opened_at: DateTime<Utc>,
    pub state: ViewState,
    /// Absent when the owner took over unasked.
    pub request: Option<TakeoverView>,
}

fn time(secs: u64) -> DateTime<Utc> {
    i64::try_from(secs)
        .ok()
        .and_then(|secs| DateTime::from_timestamp(secs, 0))
        .unwrap_or_default()
}

impl From<BrowserSessionRecord> for BrowserSessionView {
    fn from(record: BrowserSessionRecord) -> Self {
        let state = if record.control != ControlState::User {
            ViewState::Working
        } else if record.is_taken() {
            ViewState::Taken
        } else {
            ViewState::Waiting
        };
        let host = page_host(&record.current_url).ok();
        let url = host
            .is_some()
            .then(|| without_query(&record.current_url).to_owned());
        let request = record.takeover.and_then(|takeover| {
            Some(TakeoverView {
                id: takeover.id,
                reason: takeover.reason?,
                status: takeover.status,
                created_at: time(takeover.created_at_secs),
                expires_at: time(takeover.expires_at_secs),
            })
        });
        Self {
            host,
            url,
            tab: None,
            opened_at: time(record.created_at_secs),
            state,
            request,
            id: record.id,
        }
    }
}

impl AgentBrowser {
    /// The open session to show the owner: one that waits for them or that
    /// they have, else the newest.
    pub async fn current_session<H: BrowserHost>(
        host: &H,
    ) -> Result<Option<BrowserSessionView>, PackageError> {
        let now = host.now_secs();
        let current = Self::records(host)
            .await?
            .into_iter()
            .filter(|record| record.state == SessionState::Ready && !is_expired(record, now))
            .max_by_key(|record| (record.control == ControlState::User, record.created_at_secs));
        let Some(record) = current else {
            return Ok(None);
        };
        // The browser is shown without it.
        let tab = host.tab_mark(&record.id).await.ok();
        Ok(Some(BrowserSessionView {
            tab,
            ..BrowserSessionView::from(record)
        }))
    }
}
