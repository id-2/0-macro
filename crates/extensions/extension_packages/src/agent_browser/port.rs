//! What `rox.agent-browser` needs from outside: a browser runtime
//! ([`BrowserRuntime`]), and a place for its records ([`BrowserStorage`]).
//!
//! The runtime port is shaped by what hosted runtimes offer: the list of
//! addresses is fixed when a session opens and holds at most
//! [`MAX_ALLOWED_HOSTS`]; an idle session closes by itself within
//! [`IDLE_LIMIT_SECS`]; and cookies can be read out of one session and put into
//! the next.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::future::Future;
use std::time::Duration;

/// The most address patterns a session may be opened with.
pub const MAX_ALLOWED_HOSTS: usize = 50;

/// How long an unused session stays open. Hosted runtimes close it then
/// whatever they are asked.
pub const IDLE_LIMIT_SECS: u64 = 20 * 60;

/// The error code of [`BrowserRuntime`] calls on a session the runtime has
/// closed.
pub const SESSION_CLOSED: &str = "session_closed";

/// The error code of [`BrowserStorage::storage_set`] when the value was changed
/// since it was read.
pub const REVISION_CONFLICT: &str = "revision_conflict";

/// The error code of a step that is the owner's alone: anything with a
/// password, a one-time code or a payment.
pub const OWNER_STEP: &str = "owner_step";

/// The error code of a step meant for a page on another host than the browser
/// is on.
pub const PAGE_MOVED: &str = "page_moved";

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
    /// Grows with every picture of a session.
    pub sequence: u64,
    pub url: String,
    pub mime_type: String,
    /// Empty when there is no picture.
    pub jpeg_base64: String,
    pub captured_at_secs: u64,
}

/// One kind of step in a browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserAction {
    /// Open an address.
    Navigate,
    /// Read the page's text.
    #[default]
    Read,
    /// Type into a field, in place of what it holds.
    Fill,
    /// Click something.
    Click,
    /// Submit a form.
    Submit,
    /// Attach a file; `value` is the id of the owner's file.
    Upload,
    /// Run a script in the page.
    Script,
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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionRequest {
    pub action: BrowserAction,
    /// The element, as the newest reading of the page names it.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub element_ref: Option<String>,
    /// Where the element is and what it is, as that reading says. Whoever
    /// approves the step reads these, so the step is not taken when the page
    /// says otherwise by then. A step by ref needs all three.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The element as a CSS selector, from callers that know no refs.
    pub selector: Option<String>,
    pub value: Option<String>,
    pub url: Option<String>,
}

/// What a step led to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionOutcome {
    /// Where the page is after the step, redirects included. The agent gets it
    /// without what follows the path.
    pub url: String,
    /// The page as it is now, with refs for what can be used on it.
    pub output_text: String,
    pub frame: PreviewFrame,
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
    /// Where the runtime keeps the session's pictures; empty when it keeps none.
    pub capture_dir: String,
    /// The first page, as [`BrowserActionOutcome::output_text`] gives one.
    pub output_text: String,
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

/// A stored value and the revision it was read at.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// The records and permissions of the package, for one owner of sessions.
pub trait BrowserStorage: Send + Sync {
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
}

/// The browsers behind the package.
///
/// A runtime blocks every address outside the session's list: pages, the
/// redirects they answer with and what they fetch. The request then answers
/// 403, and a step whose own page was blocked fails with `host_not_allowed`.
/// Text and pictures it returns never show what is typed in password fields.
/// Every call ends within the time a tool call has, and one on a session that
/// is gone fails with [`SESSION_CLOSED`].
pub trait BrowserRuntime: Send + Sync {
    /// Open an isolated session, without the user's app being open. One that
    /// fails leaves no session behind.
    fn open_session(
        &self,
        request: OpenSession<'_>,
    ) -> impl Future<Output = Result<OpenedSession, PackageError>> + Send;

    /// Take one step. One on a password, one-time code or payment is not
    /// taken: it fails with [`OWNER_STEP`].
    ///
    /// `may_act` is awaited when nothing is left to wait for but the step
    /// itself. Its error is the answer, and nothing is done then.
    fn act(
        &self,
        browser_session_id: &str,
        request: &BrowserActionRequest,
        may_act: impl Future<Output = Result<(), PackageError>> + Send,
    ) -> impl Future<Output = Result<BrowserActionOutcome, PackageError>> + Send;

    /// Where the page is now. It may have moved by itself since the last step.
    fn current_url(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<String, PackageError>> + Send;

    /// A mark of the tab on screen: another one once another tab is, and
    /// nothing that opens or names the tab. Answers soon or not at all.
    fn tab_mark(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<String, PackageError>> + Send;

    /// Take a picture of the page.
    fn capture_preview(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<PreviewFrame, PackageError>> + Send;

    /// How long ago a person last used the page. The first call starts the
    /// clock. Every call waits for a step that is being taken, and makes the
    /// refs the agent has read invalid.
    fn owner_idle_secs(
        &self,
        browser_session_id: &str,
    ) -> impl Future<Output = Result<u64, PackageError>> + Send;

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

    /// Close the session and remove its pictures. Closing one that is closed,
    /// or that the runtime closed, succeeds.
    fn close_session(
        &self,
        browser_session_id: &str,
        capture_dir: &str,
    ) -> impl Future<Output = Result<(), PackageError>> + Send;
}

/// Everything the package runs on: storage, a runtime and a clock.
pub trait BrowserHost: BrowserStorage + BrowserRuntime {
    fn now_secs(&self) -> u64;

    /// Let `time` pass.
    fn pause(&self, time: Duration) -> impl Future<Output = ()> + Send;
}
