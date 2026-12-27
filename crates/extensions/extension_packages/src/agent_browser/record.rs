//! What is stored about a session, and changing it while others do.

use super::access::{Visit, without_query};
use super::port::{BrowserHost, PackageError, PreviewFrame, REVISION_CONFLICT, Stored};
use super::takeover::Takeover;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The longest a session is used, however busy it is.
pub const HARD_LIMIT_SECS: u64 = 8 * 60 * 60;

/// Writers of one session record that may get in each other's way before a
/// change is given up.
const RECORD_ATTEMPTS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionState {
    Ready,
    Stopped,
    Closed,
}

/// Whose turn it is in the browser. While the owner is only asked to take
/// over it is `User` already, so that releases that know no [`Takeover`]
/// refuse the agent's steps too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlState {
    Agent,
    User,
    Revoked,
}

/// A session as it is stored. Several releases write the same record, so a
/// new field needs a default, and what a release does not know it keeps in
/// [`Self::unknown`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSessionRecord {
    pub id: String,
    pub agent_session_id: String,
    pub runtime_id: String,
    pub state: SessionState,
    pub control: ControlState,
    pub current_url: String,
    pub capture_dir: String,
    pub created_at_secs: u64,
    pub last_activity_secs: u64,
    pub expires_at_secs: u64,
    pub last_frame: Option<PreviewFrame>,
    /// The access the session was opened with.
    #[serde(default)]
    pub access_revision: i64,
    /// Whether the owner was told that the session waits for them to watch.
    #[serde(default)]
    pub waiting_for_owner: bool,
    /// How long the session ran, once it is closed.
    #[serde(default)]
    pub billed_secs: Option<u64>,
    /// How much of that was charged already.
    #[serde(default)]
    pub charged_secs: u64,
    /// The last time the owner was asked to take over, or did.
    #[serde(default)]
    pub takeover: Option<Takeover>,
    /// Fields of a newer release.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl BrowserSessionRecord {
    /// How long the session has run at `now`. The runtime closes an unused
    /// one by itself, so its time ends where its idle time did.
    pub(super) fn ran_secs(&self, now: u64) -> u64 {
        self.billed_secs.unwrap_or_else(|| {
            now.min(self.expires_at_secs)
                .saturating_sub(self.created_at_secs)
        })
    }
}

pub(super) fn session_key(browser_session_id: &str) -> String {
    format!("sessions/{browser_session_id}")
}

pub(super) fn read_record(value: Value) -> Result<BrowserSessionRecord, PackageError> {
    serde_json::from_value(value)
        .map_err(|_| PackageError::new("invalid_input", "corrupt browser session record"))
}

pub(super) fn record_value(record: &BrowserSessionRecord) -> Result<Value, PackageError> {
    serde_json::to_value(record)
        .map_err(|_| PackageError::new("invalid_input", "failed to serialize session"))
}

async fn load_stored<H: BrowserHost>(
    host: &H,
    browser_session_id: &str,
) -> Result<Stored, PackageError> {
    host.storage_get(&session_key(browser_session_id))
        .await?
        .ok_or_else(|| PackageError::new("not_found", "browser session not found"))
}

pub(super) async fn load_session<H: BrowserHost>(
    host: &H,
    browser_session_id: &str,
) -> Result<BrowserSessionRecord, PackageError> {
    read_record(load_stored(host, browser_session_id).await?.value)
}

/// Change a session's record as it is now. The owner takes over and revokes
/// control while a step runs, so a record read before the step is out of date
/// after it.
pub(super) async fn update_session<H: BrowserHost>(
    host: &H,
    browser_session_id: &str,
    change: impl Fn(&mut BrowserSessionRecord) -> Result<(), PackageError> + Send + Sync,
) -> Result<BrowserSessionRecord, PackageError> {
    for _ in 0..RECORD_ATTEMPTS {
        let stored = load_stored(host, browser_session_id).await?;
        let mut record = read_record(stored.value)?;
        change(&mut record)?;
        let saved = host
            .storage_set(
                &session_key(browser_session_id),
                record_value(&record)?,
                Some(stored.revision),
            )
            .await;
        match saved {
            Ok(()) => return Ok(record),
            Err(error) if error.code == REVISION_CONFLICT => {}
            Err(error) => return Err(error),
        }
    }
    Err(PackageError::new(
        REVISION_CONFLICT,
        "the browser session kept changing; try again",
    ))
}

pub(super) fn require_owned(
    record: &BrowserSessionRecord,
    caller: &str,
) -> Result<(), PackageError> {
    if record.agent_session_id != caller {
        return Err(PackageError::new(
            "session_not_owned",
            "session does not belong to this agent session",
        ));
    }
    Ok(())
}

pub(super) fn require_agent_control(record: &BrowserSessionRecord) -> Result<(), PackageError> {
    let detail = match record.control {
        ControlState::Agent => return Ok(()),
        ControlState::User => "user took over browser session",
        ControlState::Revoked => "user revoked browser control; nothing was done",
    };
    Err(PackageError::new("control_revoked", detail))
}

pub(super) fn session_over() -> PackageError {
    PackageError::new(
        "session_stopped_or_expired",
        "session stopped or expired; open a new session",
    )
}

pub(super) fn require_running(record: &BrowserSessionRecord, now: u64) -> Result<(), PackageError> {
    if record.state != SessionState::Ready || is_expired(record, now) {
        return Err(session_over());
    }
    Ok(())
}

pub(super) fn is_expired(record: &BrowserSessionRecord, now: u64) -> bool {
    now >= record.expires_at_secs || now.saturating_sub(record.created_at_secs) >= HARD_LIMIT_SECS
}

/// A frame as the agent sees it and as it is stored: after a sign-in the
/// page's address can still carry the code or token it was given.
pub(super) fn shown_frame(frame: PreviewFrame) -> PreviewFrame {
    PreviewFrame {
        url: without_query(&frame.url).to_owned(),
        ..frame
    }
}

pub(super) fn visit<'a>(record: &'a BrowserSessionRecord, host: &'a str) -> Visit<'a> {
    Visit {
        host,
        browser_session_id: Some(&record.id),
        revision: record.access_revision,
    }
}
