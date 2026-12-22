//! What a browser runtime has to do for `rox.agent-browser`.
//!
//! The port is shaped by what hosted runtimes offer: the list of addresses is
//! fixed when a session opens and holds at most [`MAX_ALLOWED_HOSTS`]; an idle
//! session closes by itself within [`IDLE_LIMIT_SECS`]; a person takes over for
//! a while and hands back or does not; and cookies can be read out of one
//! session and put into the next.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::future::Future;

/// The most address patterns a session may be opened with.
pub const MAX_ALLOWED_HOSTS: usize = 50;

/// How long an unused session stays open. Hosted runtimes close it then
/// whatever they are asked.
pub const IDLE_LIMIT_SECS: u64 = 20 * 60;

/// The error code of [`BrowserHost`] calls on a session the runtime has closed.
pub const SESSION_CLOSED: &str = "session_closed";

/// The error code of [`BrowserHost::storage_set`] when the value was changed
/// since it was read.
pub const REVISION_CONFLICT: &str = "revision_conflict";

/// Why something was not done: a stable code and one line of detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    /// The code callers and the model decide by.
    pub code: &'static str,
    /// What happened. Never holds a secret.
    pub detail: String,
}

impl PackageError {
    /// An error with `code`.
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// A picture of the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    pub sequence: u64,
    pub url: String,
    pub mime_type: String,
    pub jpeg_base64: String,
    pub captured_at_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_base64: Option<String>,
}

/// Accessibility ref node exposed to the agent and UI (for example `@e1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessibilityRef {
    pub ref_id: String,
    pub role: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default)]
    pub focusable: bool,
    #[serde(default)]
    pub disabled: bool,
}

/// One kind of step in a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserAction {
    /// Open an address.
    Navigate,
    /// Read the page's text.
    Read,
    /// Type into a field.
    Fill,
    /// Click something.
    Click,
    /// Submit a form.
    Submit,
    /// Attach a file; `value` is the id of the owner's file.
    Upload,
    /// Run a script in the page.
    Script,
    /// Scroll the page viewport by deltaX/deltaY.
    Scroll,
    /// Press a keyboard key.
    PressKey,
}

impl BrowserAction {
    /// Whether the step can change something on the site, rather than only
    /// read it. A click may buy as well as open.
    #[must_use]
    pub fn changes_site(self) -> bool {
        !matches!(self, Self::Navigate | Self::Read)
    }
}

/// A step to take.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionRequest {
    pub action: BrowserAction,
    pub selector: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ref_id: Option<String>,
    pub value: Option<String>,
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// What a step led to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionOutcome {
    /// Where the page is after the step, redirects included. The agent gets it
    /// without what follows the path.
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub output_text: String,
    pub frame: PreviewFrame,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<AccessibilityRef>,
}

/// A session to open.
#[derive(Debug)]
pub struct OpenSession<'a> {
    /// The machine or region to open it on, where the runtime has a choice.
    pub runtime_id: &'a str,
    /// Everything the session may load: host names, and `*.` before a name for
    /// what is under it. It holds for the session's whole life.
    pub allowed_hosts: &'a [String],
    /// Logins to put in place before the first page loads.
    pub logins: &'a [LoginState],
    /// The first page; a blank one when absent.
    pub url: Option<&'a str>,
}

/// A session that was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedSession {
    pub id: String,
    /// Where the runtime keeps the session's pictures.
    pub capture_dir: String,
    pub frame: PreviewFrame,
}

/// A cookie, those a page's scripts can't read included.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginCookie {
    pub name: String,
    pub value: String,
    /// The host, or a domain with a leading dot.
    pub domain: String,
    pub path: String,
    /// When it ends; absent for one that lasts as long as its browser.
    pub expires_at_secs: Option<u64>,
    pub http_only: bool,
    pub secure: bool,
    pub same_site: Option<String>,
}

/// The local storage of one origin.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OriginStorage {
    pub origin: String,
    pub items: BTreeMap<String, String>,
}

/// What signs a browser in to a site. A secret: it has no serialized form
/// besides [`Self::to_secret_bytes`], and printing it prints only its size.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct LoginState {
    pub cookies: Vec<LoginCookie>,
    pub storage: Vec<OriginStorage>,
}

impl std::fmt::Debug for LoginState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LoginState")
            .field("cookies", &self.cookies.len())
            .field("origins", &self.storage.len())
            .finish_non_exhaustive()
    }
}

impl LoginState {
    /// The login as bytes, to be encrypted at once.
    pub fn to_secret_bytes(&self) -> Result<Vec<u8>, PackageError> {
        serde_json::to_vec(&(&self.cookies, &self.storage)).map_err(|_| unreadable_login())
    }

    /// Read back what [`Self::to_secret_bytes`] gave.
    pub fn from_secret_bytes(bytes: &[u8]) -> Result<Self, PackageError> {
        let (cookies, storage) = serde_json::from_slice(bytes).map_err(|_| unreadable_login())?;
        Ok(Self { cookies, storage })
    }

    /// When the last of its cookies ends, if any of them says.
    #[must_use]
    pub fn expires_at_secs(&self) -> Option<u64> {
        self.cookies
            .iter()
            .filter_map(|cookie| cookie.expires_at_secs)
            .max()
    }
}

/// The serde error is left out: it can quote the login.
fn unreadable_login() -> PackageError {
    PackageError::new("invalid_login", "the login could not be read")
}

/// Whether a person watching a session's screen can also use it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenMode {
    /// Only look.
    View,
    /// Use the mouse and keyboard.
    Control,
}

/// The address of a session's live screen. Whoever has it sees the screen, so
/// it is given to the authenticated owner alone and made anew each time: never
/// stored, logged or shown to the model. It has no serialized form, and
/// printing it does not show it.
pub struct LiveScreenLink(String);

impl LiveScreenLink {
    /// Keep `url` out of logs and stored values.
    #[must_use]
    pub fn new(url: String) -> Self {
        Self(url)
    }

    /// The address, for the owner's own response.
    #[must_use]
    pub fn into_secret_url(self) -> String {
        self.0
    }
}

impl std::fmt::Debug for LiveScreenLink {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LiveScreenLink(..)")
    }
}

/// Asks a person to use the browser themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoverRequest {
    /// What they are asked to do, in the bot's words.
    pub instructions: String,
    /// How long to wait for them.
    pub timeout_secs: u64,
}

/// How a takeover ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeoverOutcome {
    /// They did it and handed the browser back.
    Done,
    /// They, or the runtime, gave up.
    Failed { reason: String },
    /// Nobody finished in time.
    TimedOut,
}

/// A stored value and the revision it was read at.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// The storage and the browser runtime behind the package.
///
/// A runtime blocks every address outside the session's list: pages, the
/// redirects they answer with and what they fetch. The request then answers
/// 403, and a step whose own page was blocked fails with `host_not_allowed`.
/// Text and pictures it returns never show what is typed in password fields.
pub trait BrowserHost: Send + Sync {
    fn now_secs(&self) -> u64;

    fn has_permission(&self, capability: &str) -> bool;

    fn storage_get(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<Stored>, PackageError>> + Send;

    /// Store a value. With `if_revision`, only over that revision; otherwise
    /// it fails with [`REVISION_CONFLICT`].
    fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;

    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>> + Send;

    fn storage_list(
        &self,
        prefix: &str,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>> + Send;

    /// Open an isolated session, without the user's app being open.
    fn open_session(
        &self,
        request: OpenSession<'_>,
    ) -> impl Future<Output = Result<OpenedSession, PackageError>> + Send;

    /// Take one step.
    fn act(
        &self,
        browser_session_id: &str,
        request: &BrowserActionRequest,
    ) -> impl Future<Output = Result<BrowserActionOutcome, PackageError>> + Send;

    /// Where the page is now. It may have moved by itself since the last step.
    fn current_url(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<String, PackageError>> + Send;

    /// Take a picture of the page.
    fn capture_preview(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<PreviewFrame, PackageError>> + Send;

    /// Ask a person to take over and wait until they finish or the time runs
    /// out, keeping the session alive meanwhile.
    fn request_takeover(
        &self,
        browser_session_id: &str,
        request: &TakeoverRequest,
    ) -> impl Future<Output = Result<TakeoverOutcome, PackageError>> + Send;

    /// Make a new link to the live screen.
    fn live_screen(
        &self,
        browser_session_id: &str,
        mode: ScreenMode,
    ) -> impl Future<Output = Result<LiveScreenLink, PackageError>> + Send;

    /// Read the cookies and storage of `site` and what is under it.
    fn export_login(
        &self,
        browser_session_id: &str,
        site: &str,
    ) -> impl Future<Output = Result<LoginState, PackageError>> + Send;

    /// Start the idle time over.
    fn keep_alive(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;

    /// How long the session has run, as the runtime bills it. Also answers for
    /// a closed session.
    fn billed_secs(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send;

    /// Close the session and remove its pictures. Closing one that is closed,
    /// or that the runtime closed, succeeds.
    fn close_session(
        &self,
        browser_session_id: &str,
        capture_dir: &str,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;
}
