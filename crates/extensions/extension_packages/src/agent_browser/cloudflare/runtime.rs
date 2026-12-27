//! The runtime: sessions at Cloudflare and the sockets to them.

use super::cdp::Connection;
use super::page::{self, Attached, CONNECTION_LOST, Page};
use super::{cdp, login};
use crate::agent_browser::port::{
    BrowserAction, BrowserActionOutcome, BrowserActionRequest, BrowserRuntime, IDLE_LIMIT_SECS,
    LiveScreenLink, LoginState, OpenSession, OpenedSession, PackageError, PreviewFrame,
    SESSION_CLOSED, ScreenMode,
};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Error as SocketError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

const API_URL: &str = "https://api.cloudflare.com/client/v4";

/// The longest one request to Cloudflare may take.
const REQUEST_LIMIT: Duration = Duration::from_secs(10);

/// The longest anything asked of a browser may take. A tool call has 30
/// seconds.
const CALL_LIMIT: Duration = Duration::from_secs(25);

/// The longest the first page may take, once there is a session.
const OPEN_LIMIT: Duration = Duration::from_secs(18);

/// The longest the owner's app waits to hear which tab is on screen. It asks
/// again and again, and shows the browser without it.
const TAB_LIMIT: Duration = Duration::from_secs(3);

/// The largest message a browser may send.
const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

/// How long a screen link waits to be opened, the shortest Cloudflare takes.
/// Once open it stays for as long as the session.
const LINK_OPENS_WITHIN_MS: u64 = 60_000;

/// The Cloudflare account the browsers run in.
#[derive(Clone)]
pub struct CloudflareConfig {
    account_id: String,
    api_token: String,
}

impl std::fmt::Debug for CloudflareConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudflareConfig")
            .field("account_id", &self.account_id)
            .finish_non_exhaustive()
    }
}

impl CloudflareConfig {
    /// The account and an API token with "Browser Run - Edit" on it.
    pub fn new(account_id: String, api_token: String) -> Result<Self, PackageError> {
        let account_id = account_id.trim().to_owned();
        let api_token = api_token.trim().to_owned();
        let is_id = |byte: u8| byte.is_ascii_alphanumeric();
        let is_token = |byte: u8| byte.is_ascii_graphic();
        if account_id.is_empty() || !account_id.bytes().all(is_id) {
            return Err(PackageError::new(
                "invalid_config",
                "the Cloudflare account id is missing or malformed",
            ));
        }
        if api_token.is_empty() || !api_token.bytes().all(is_token) {
            return Err(PackageError::new(
                "invalid_config",
                "the Cloudflare API token is missing or malformed",
            ));
        }
        Ok(Self {
            account_id,
            api_token,
        })
    }
}

/// The socket to one session, and its tabs.
struct Session {
    connection: Connection,
    attached: Attached,
    /// One step at a time: two would click on one another's page.
    step: tokio::sync::Mutex<()>,
    /// Held while a step does something to the page, and not while what that
    /// led to is awaited and read. Whoever gets it knows that nothing is being
    /// done.
    acting: tokio::sync::Mutex<()>,
}

/// The browsers of one Cloudflare account. Keep one for the whole process: it
/// holds the sockets. Any instance can go on with a session another opened.
pub struct CloudflareBrowsers {
    config: CloudflareConfig,
    client: reqwest::Client,
    /// Where sessions are made and closed.
    sessions_url: String,
    /// Where their sockets are.
    sockets_url: String,
    open: Mutex<HashMap<String, Arc<Session>>>,
}

impl std::fmt::Debug for CloudflareBrowsers {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudflareBrowsers")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

fn unavailable() -> PackageError {
    PackageError::new(
        "browser_unavailable",
        "the browser service does not answer; try again later",
    )
}

fn session_closed() -> PackageError {
    PackageError::new(SESSION_CLOSED, "the browser was closed")
}

/// What an answer other than success means for a session that was there.
fn failure_of(status: u16) -> PackageError {
    match status {
        401 | 403 => {
            tracing::error!(status, "Cloudflare refuses the browser API token");
            unavailable()
        }
        429 => PackageError::new(
            "browser_busy",
            "too many browsers are open; try again in a minute",
        ),
        400..=499 => session_closed(),
        _ => unavailable(),
    }
}

/// A session's id is put into addresses, so it is checked first.
fn checked_id(browser_session_id: &str) -> Result<&str, PackageError> {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if (1..=64).contains(&browser_session_id.len()) && browser_session_id.bytes().all(plain) {
        Ok(browser_session_id)
    } else {
        Err(PackageError::new("not_found", "browser session not found"))
    }
}

/// `work`, or a failure once `limit` is over.
async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, PackageError>>,
) -> Result<T, PackageError> {
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or_else(|_| Err(page::failure(cdp::CdpError::TimedOut)))
}

impl CloudflareBrowsers {
    /// Opens nothing yet, and asks Cloudflare nothing.
    pub fn new(config: CloudflareConfig) -> Result<Self, PackageError> {
        Self::at(config, API_URL)
    }

    /// The same, with the API at `api_url`.
    pub(super) fn at(config: CloudflareConfig, api_url: &str) -> Result<Self, PackageError> {
        // Two TLS libraries are built in, so sockets need to be told which.
        // Fails when the process chose one already, which is as good.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let client = reqwest::Client::builder()
            .timeout(REQUEST_LIMIT)
            .build()
            .map_err(|_| unavailable())?;
        let sessions_url = format!(
            "{api_url}/accounts/{}/browser-run/devtools/browser",
            config.account_id
        );
        Ok(Self {
            // `http` becomes `ws`, and `https` `wss`.
            sockets_url: sessions_url.replacen("http", "ws", 1),
            sessions_url,
            config,
            client,
            open: Mutex::default(),
        })
    }

    fn open_sessions(&self) -> MutexGuard<'_, HashMap<String, Arc<Session>>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn request(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<(StatusCode, Value), PackageError> {
        // A reqwest error can name the address, and a link's address is
        // secret, so only its kind is told.
        let failed = |error: reqwest::Error| {
            tracing::warn!(
                timeout = error.is_timeout(),
                connect = error.is_connect(),
                "a request to Cloudflare's browsers failed"
            );
            unavailable()
        };
        let response = request
            .bearer_auth(&self.config.api_token)
            .send()
            .await
            .map_err(failed)?;
        let status = response.status();
        let body = response.bytes().await.map_err(failed)?;
        Ok((status, serde_json::from_slice(&body).unwrap_or_default()))
    }

    async fn create(&self, allowed_hosts: &[String]) -> Result<String, PackageError> {
        let url = format!(
            "{}?keep_alive={}",
            self.sessions_url,
            IDLE_LIMIT_SECS * 1_000
        );
        let body = json!({ "guardrails": { "allowedDomains": allowed_hosts } });
        let (status, answer) = self.request(self.client.post(url).json(&body)).await?;
        if !status.is_success() {
            return Err(match failure_of(status.as_u16()) {
                // There was no session yet: the list itself was refused.
                error if error.code == SESSION_CLOSED => PackageError::new(
                    "invalid_input",
                    "the browser did not accept the list of sites",
                ),
                error => error,
            });
        }
        let id = answer["sessionId"].as_str().ok_or_else(unavailable)?;
        checked_id(id).map(str::to_owned)
    }

    async fn delete(&self, id: &str) -> Result<(), PackageError> {
        let url = format!("{}/{id}", self.sessions_url);
        let (status, _) = self.request(self.client.delete(url)).await?;
        if status.is_success() {
            return Ok(());
        }
        match failure_of(status.as_u16()) {
            error if error.code == SESSION_CLOSED => Ok(()),
            error => Err(error),
        }
    }

    async fn connect(&self, id: &str) -> Result<Session, PackageError> {
        let mut request = format!("{}/{id}", self.sockets_url)
            .into_client_request()
            .map_err(|_| unavailable())?;
        let mut token = HeaderValue::try_from(format!("Bearer {}", self.config.api_token))
            .map_err(|_| unavailable())?;
        token.set_sensitive(true);
        request.headers_mut().insert(AUTHORIZATION, token);
        let limits = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE_BYTES))
            .max_frame_size(Some(MAX_MESSAGE_BYTES));

        let connecting = tokio_tungstenite::connect_async_with_config(request, Some(limits), true);
        let socket = match tokio::time::timeout(REQUEST_LIMIT, connecting).await {
            Ok(Ok((socket, _))) => socket,
            Ok(Err(SocketError::Http(response))) => {
                return Err(failure_of(response.status().as_u16()));
            }
            Ok(Err(_)) | Err(_) => return Err(unavailable()),
        };
        let connection = Connection::new(socket);
        connection
            .send(
                None,
                "Browser.setDownloadBehavior",
                json!({ "behavior": "deny", "eventsEnabled": true }),
            )
            .await
            .map_err(page::failure)?;
        Ok(Session {
            connection,
            attached: Attached::default(),
            step: tokio::sync::Mutex::default(),
            acting: tokio::sync::Mutex::default(),
        })
    }

    /// The socket to a session, opened anew when there is none.
    async fn session(&self, id: &str) -> Result<Arc<Session>, PackageError> {
        let id = checked_id(id)?;
        let known = self.open_sessions().get(id).cloned();
        if let Some(session) = known
            && session.connection.is_open()
        {
            return Ok(session);
        }
        let connected = self.connect(id).await.map_err(|error| match error.code {
            CONNECTION_LOST => unavailable(),
            _ => error,
        });
        let session = Arc::new(connected?);
        let mut open = self.open_sessions();
        // Sessions that closed by themselves are forgotten here.
        open.retain(|_, other| other.connection.is_open());
        open.insert(id.to_owned(), Arc::clone(&session));
        Ok(session)
    }

    /// Do `work` in a session. A socket that breaks meanwhile is not used
    /// again, and the work is not repeated: a click may have gone through.
    async fn with_session<T, W: Future<Output = Result<T, PackageError>>>(
        &self,
        id: &str,
        work: impl FnOnce(Arc<Session>) -> W,
    ) -> Result<T, PackageError> {
        let session = self.session(id).await?;
        match work(session).await {
            Err(error) if error.code == CONNECTION_LOST => {
                // Is the session gone, or only the socket?
                self.session(id).await?;
                Err(PackageError::new(
                    "page_failed",
                    "the browser lost its connection during the step; read the page to see \
                     whether it was taken",
                ))
            }
            result => result,
        }
    }

    async fn first_page(
        &self,
        id: &str,
        request: &OpenSession<'_>,
    ) -> Result<(String, String, String), PackageError> {
        self.with_session(id, |session| async move {
            let connection = &session.connection;
            let _acts = connection.agent_acts();
            let page = session.attached.page(connection).await?;
            login::restore(connection, &page, request.logins).await?;
            let Some(url) = request.url else {
                return Ok(("about:blank".to_owned(), String::new(), String::new()));
            };
            page.navigate(connection, url).await?;
            page.settle(connection).await?;
            look(&session, None).await
        })
        .await
    }
}

/// The address, the text and a picture of the tab on screen.
async fn look(
    session: &Session,
    selector: Option<&str>,
) -> Result<(String, String, String), PackageError> {
    let connection = &session.connection;
    let page = session.attached.page(connection).await?;
    let text = page.read(connection, selector).await?;
    let picture = page.picture(connection).await?;
    let url = page::current_url(connection).await?;
    Ok((url, text, picture))
}

/// Let what a step led to happen, in the tab that is on screen afterwards.
async fn settle_on_screen(session: &Session, before: &Page) -> Result<(), PackageError> {
    let connection = &session.connection;
    match before.settle(connection).await {
        // The tab may have closed itself, as sign-in windows do.
        Err(error) if error.code == "page_failed" => {}
        settled => settled?,
    }
    let after = session.attached.page(connection).await?;
    if after.target != before.target {
        after.settle(connection).await?;
    }
    Ok(())
}

impl BrowserRuntime for CloudflareBrowsers {
    async fn open_session(&self, request: OpenSession<'_>) -> Result<OpenedSession, PackageError> {
        let id = self.create(request.allowed_hosts).await?;
        match within(OPEN_LIMIT, self.first_page(&id, &request)).await {
            Ok((url, output_text, picture)) => Ok(OpenedSession {
                id,
                capture_dir: String::new(),
                output_text,
                frame: page::frame(url, picture),
            }),
            Err(error) => {
                // Should this fail too, Cloudflare closes it once it is idle.
                let _ = self.close_session(&id, "").await;
                Err(if error.code == SESSION_CLOSED {
                    unavailable()
                } else {
                    error
                })
            }
        }
    }

    async fn act(
        &self,
        browser_session_id: &str,
        request: &BrowserActionRequest,
        may_act: impl Future<Output = Result<(), PackageError>> + Send,
    ) -> Result<BrowserActionOutcome, PackageError> {
        let step = self.with_session(browser_session_id, |session| async move {
            let _step = session.step.lock().await;
            let connection = &session.connection;
            let page = session.attached.page(connection).await?;
            let acting = session.acting.lock().await;
            may_act.await?;
            let _acts = connection.agent_acts();
            page.dismiss_dialog(connection).await?;

            let mut given = None;
            match (request.action, &request.url, &request.value) {
                (BrowserAction::Navigate, Some(url), _) => page.navigate(connection, url).await?,
                (BrowserAction::Script, _, Some(script)) => {
                    given = Some(page.run_script(connection, script).await?);
                }
                (BrowserAction::Navigate, None, _) | (BrowserAction::Script, _, None) => {
                    return Err(PackageError::new(
                        "invalid_input",
                        "value or url is required",
                    ));
                }
                (BrowserAction::Read, ..) => {}
                _ => page.step(connection, request).await?,
            }
            drop(acting);
            match request.action {
                BrowserAction::Navigate | BrowserAction::Read => page.settle(connection).await?,
                _ => settle_on_screen(&session, &page).await?,
            }
            // Elsewhere the selector named what was used, not what to read.
            let selector = request
                .selector
                .as_deref()
                .filter(|_| request.action == BrowserAction::Read);
            let (url, text, picture) = look(&session, selector).await?;
            Ok(BrowserActionOutcome {
                output_text: given.unwrap_or(text),
                frame: page::frame(url.clone(), picture),
                url,
            })
        });
        within(CALL_LIMIT, step).await
    }

    async fn current_url(&self, browser_session_id: &str) -> Result<String, PackageError> {
        let url = self.with_session(browser_session_id, |session| async move {
            page::current_url(&session.connection).await
        });
        within(CALL_LIMIT, url).await
    }

    async fn tab_mark(&self, browser_session_id: &str) -> Result<String, PackageError> {
        let tab = self.with_session(browser_session_id, |session| async move {
            page::current_tab(&session.connection).await
        });
        let tab = within(TAB_LIMIT, tab).await?;
        // A tab's own id is what live links are made for, so it stays here.
        let mark = Sha256::digest(format!("{browser_session_id}:{tab}"));
        Ok(hex::encode(&mark[..8]))
    }

    async fn capture_preview(
        &self,
        browser_session_id: &str,
    ) -> Result<PreviewFrame, PackageError> {
        let frame = self.with_session(browser_session_id, |session| async move {
            let _step = session.step.lock().await;
            let connection = &session.connection;
            let _acts = connection.agent_acts();
            let page = session.attached.page(connection).await?;
            page.dismiss_dialog(connection).await?;
            let picture = page.picture(connection).await?;
            let url = page::current_url(connection).await?;
            Ok(page::frame(url, picture))
        });
        within(CALL_LIMIT, frame).await
    }

    async fn owner_idle_secs(&self, browser_session_id: &str) -> Result<u64, PackageError> {
        let idle = self.with_session(browser_session_id, |session| async move {
            let _nothing_is_done = session.acting.lock().await;
            let page = session.attached.page(&session.connection).await?;
            let answer = page
                .ask(&session.connection, json!({ "op": "idle" }))
                .await?;
            answer["seconds"]
                .as_u64()
                .ok_or_else(|| page::failure(cdp::CdpError::Refused))
        });
        within(CALL_LIMIT, idle).await
    }

    async fn live_screen(
        &self,
        browser_session_id: &str,
        mode: ScreenMode,
    ) -> Result<LiveScreenLink, PackageError> {
        let link = self.with_session(browser_session_id, |session| async move {
            let page = session.attached.page(&session.connection).await?;
            let mut link = json!({
                "mode": "tab",
                "targetId": page.target,
                "expiresInMs": LINK_OPENS_WITHIN_MS,
            });
            // Only the HTTP API makes links that can't be used to act.
            let answer = match mode {
                ScreenMode::Control => session
                    .connection
                    .send(Some(&page.session), "Cloudflare.getLiveView", link)
                    .await
                    .map_err(page::failure)?,
                ScreenMode::View => {
                    link["guardrails"] = json!({ "mode": "readonly" });
                    let id = checked_id(browser_session_id)?;
                    let url = format!("{}/{id}/live_view", self.sessions_url);
                    let (status, answer) = self.request(self.client.post(url).json(&link)).await?;
                    match status {
                        _ if status.is_success() => answer,
                        StatusCode::NOT_FOUND | StatusCode::GONE => return Err(session_closed()),
                        _ => return Err(unavailable()),
                    }
                }
            };
            ["/devtoolsFrontendUrl", "/result/devtoolsFrontendUrl"]
                .iter()
                .find_map(|pointer| answer.pointer(pointer)?.as_str())
                .filter(|url| url.starts_with("https://"))
                .map(|url| LiveScreenLink::new(url.to_owned()))
                .ok_or_else(unavailable)
        });
        within(CALL_LIMIT, link).await
    }

    async fn export_login(
        &self,
        browser_session_id: &str,
        site: &str,
    ) -> Result<LoginState, PackageError> {
        let login = self.with_session(browser_session_id, |session| async move {
            let page = session.attached.page(&session.connection).await?;
            login::export(&session.connection, &page, site).await
        });
        within(CALL_LIMIT, login).await
    }

    async fn keep_alive(&self, browser_session_id: &str) -> Result<(), PackageError> {
        // Any command starts the idle time over.
        let alive = self.with_session(browser_session_id, |session| async move {
            session
                .connection
                .send(None, "Browser.getVersion", json!({}))
                .await
                .map(drop)
                .map_err(page::failure)
        });
        within(CALL_LIMIT, alive).await
    }

    async fn close_session(&self, browser_session_id: &str, _: &str) -> Result<(), PackageError> {
        let id = checked_id(browser_session_id)?;
        self.open_sessions().remove(id);
        self.delete(id).await
    }
}
