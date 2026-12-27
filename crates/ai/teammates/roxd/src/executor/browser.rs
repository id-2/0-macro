//! Controlled browser session executor adapter (`browser`; B01).
//!
//! Enforces:
//! - Strict URL scheme and origin allowlist (blocks `file://`, `chrome://`,
//!   `javascript:`, `data:`, `tauri://`, and cloud metadata hosts).
//! - Bounded frame preview (longest side clamped to 1568px, raw payload <= 256 KiB).
//! - **Instant revoke**: revoking a lease or calling `Revoke` immediately closes
//!   the browser tab/session, cancels any pending operations, and rejects all
//!   further actions on that `(lease_id, generation)` with `permission_revoked`.

use std::collections::{HashMap, HashSet};

use agent_runtime_protocol_core::schema::executor::{
    BrowserActionKind, BrowserRequest, BrowserResponse, ExecutorErrorCode, ExecutorEvent,
    ExecutorEventPayload, LeaseChannelAddress, LeaseKey, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX,
    MAX_EXECUTOR_CHUNK_BYTES,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Blocked URL schemes that a controlled browser session must never load.
const BLOCKED_SCHEMES: &[&str] = &[
    "file:",
    "chrome:",
    "chrome-extension:",
    "edge:",
    "about:",
    "javascript:",
    "data:",
    "blob:",
    "tauri:",
    "view-source:",
];

/// Metadata endpoints always refused regardless of allowlist.
const BLOCKED_HOSTS: &[&str] = &[
    "169.254.169.254",
    "metadata.google.internal",
    "[fd00:ec2::254]",
];

/// Captured raw frame returned by a [`BrowserBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedFrame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Image MIME type.
    pub mime: String,
    /// Raw image bytes.
    pub bytes: Vec<u8>,
}

/// Abstract browser engine port (headless Chromium/Playwright or controlled tab).
pub trait BrowserBackend: Send + Sync {
    /// Open an isolated tab/context and navigate to `initial_url`.
    fn open_tab(
        &mut self,
        tab_id: &str,
        headless: bool,
        initial_url: &str,
        width: u32,
        height: u32,
    ) -> AdapterResult<String>;

    /// Navigate an existing tab to `url`, returning `(final_url, title)`.
    fn navigate(&mut self, tab_id: &str, url: &str) -> AdapterResult<(String, String)>;

    /// Perform one bounded action inside `tab_id`.
    fn perform_action(&mut self, tab_id: &str, action: &BrowserActionKind) -> AdapterResult<()>;

    /// Capture a frame bounded by `max_dimension_px`.
    fn capture_frame(
        &mut self,
        tab_id: &str,
        max_dimension_px: u32,
    ) -> AdapterResult<CapturedFrame>;

    /// Immediately terminate the tab/session and discard its ephemeral state.
    fn close_tab(&mut self, tab_id: &str) -> AdapterResult<()>;
}

/// Deterministic in-memory browser backend for offline tests.
#[derive(Debug, Default)]
pub struct InMemoryBrowserBackend {
    tabs: HashMap<String, FakeBrowserTab>,
    closed_tabs: Vec<String>,
    /// Optional oversized frame injection for testing bounds enforcement.
    pub scripted_frame: Option<CapturedFrame>,
}

#[derive(Debug)]
struct FakeBrowserTab {
    url: String,
    width: u32,
    height: u32,
    actions: Vec<BrowserActionKind>,
}

impl InMemoryBrowserBackend {
    /// Tabs that were closed/revoked (independent observation).
    #[must_use]
    pub fn closed_tabs(&self) -> &[String] {
        &self.closed_tabs
    }

    /// Number of currently live tabs.
    #[must_use]
    pub fn live_tab_count(&self) -> usize {
        self.tabs.len()
    }
}

impl BrowserBackend for InMemoryBrowserBackend {
    fn open_tab(
        &mut self,
        tab_id: &str,
        _headless: bool,
        initial_url: &str,
        width: u32,
        height: u32,
    ) -> AdapterResult<String> {
        self.tabs.insert(
            tab_id.to_owned(),
            FakeBrowserTab {
                url: initial_url.to_owned(),
                width,
                height,
                actions: Vec::new(),
            },
        );
        Ok(initial_url.to_owned())
    }

    fn navigate(&mut self, tab_id: &str, url: &str) -> AdapterResult<(String, String)> {
        let tab = self.tabs.get_mut(tab_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            )
        })?;
        tab.url = url.to_owned();
        Ok((url.to_owned(), format!("Page {url}")))
    }

    fn perform_action(&mut self, tab_id: &str, action: &BrowserActionKind) -> AdapterResult<()> {
        let tab = self.tabs.get_mut(tab_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            )
        })?;
        tab.actions.push(action.clone());
        Ok(())
    }

    fn capture_frame(
        &mut self,
        tab_id: &str,
        max_dimension_px: u32,
    ) -> AdapterResult<CapturedFrame> {
        let tab = self.tabs.get(tab_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            )
        })?;
        if let Some(frame) = &self.scripted_frame {
            return Ok(frame.clone());
        }
        let max_dim = max_dimension_px.min(MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
        Ok(CapturedFrame {
            width: tab.width.min(max_dim),
            height: tab.height.min(max_dim),
            mime: "image/png".to_owned(),
            bytes: vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        })
    }

    fn close_tab(&mut self, tab_id: &str) -> AdapterResult<()> {
        if self.tabs.remove(tab_id).is_some() {
            self.closed_tabs.push(tab_id.to_owned());
        }
        Ok(())
    }
}

#[derive(Debug)]
struct ManagedBrowserSession {
    tab_id: String,
    next_event_seq: u64,
}

/// Controlled browser session adapter with instant revoke.
pub struct BrowserAdapter<B: BrowserBackend = InMemoryBrowserBackend> {
    backend: B,
    sessions: HashMap<LeaseKey, ManagedBrowserSession>,
    revoked_leases: HashSet<LeaseKey>,
}

impl<B: BrowserBackend> BrowserAdapter<B> {
    /// Create a new browser adapter.
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            sessions: HashMap::new(),
            revoked_leases: HashSet::new(),
        }
    }

    /// Borrow the backend for diagnostics/tests.
    #[must_use]
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably borrow the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Instant revoke / cleanup hook: immediately tears down the tab and
    /// permanently marks `lease_key` revoked so no late action can run.
    pub fn revoke_lease(
        &mut self,
        channel: &LeaseChannelAddress,
        reason: &str,
    ) -> Option<ExecutorEvent> {
        let lease_key = channel.lease_key();
        self.revoked_leases.insert(lease_key.clone());
        if let Some(session) = self.sessions.remove(&lease_key) {
            let _ = self.backend.close_tab(&session.tab_id);
            return Some(ExecutorEvent {
                channel: channel.clone(),
                seq: session.next_event_seq,
                payload: ExecutorEventPayload::BrowserRevoked {
                    reason: reason.to_owned(),
                },
            });
        }
        None
    }

    /// Cleanup hook called by [`crate::executor::LocalLeaseManager`] on stop or TTL expiry.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        self.revoked_leases.insert(lease_key.clone());
        if let Some(session) = self.sessions.remove(lease_key) {
            let _ = self.backend.close_tab(&session.tab_id);
        }
    }

    /// Execute one browser request under the lease's `allowed_origins`.
    pub fn execute(
        &mut self,
        channel: &LeaseChannelAddress,
        allowed_origins: &[String],
        request: BrowserRequest,
    ) -> AdapterResult<(BrowserResponse, Vec<ExecutorEvent>)> {
        let lease_key = channel.lease_key();
        if self.revoked_leases.contains(&lease_key) {
            return Err((
                ExecutorErrorCode::PermissionRevoked,
                "browser session has been revoked".to_owned(),
            ));
        }

        let mut events = Vec::new();
        match request {
            BrowserRequest::OpenSession {
                headless,
                initial_url,
                viewport_width,
                viewport_height,
            } => {
                validate_browser_url(&initial_url, allowed_origins)?;
                if self.sessions.contains_key(&lease_key) {
                    return Err((
                        ExecutorErrorCode::ResourceBusy,
                        "browser session already open for this lease".to_owned(),
                    ));
                }
                let width = viewport_width.clamp(1, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
                let height = viewport_height.clamp(1, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
                let tab_id = format!("tab-{}-g{}", lease_key.lease_id, lease_key.generation);
                let current_url =
                    self.backend
                        .open_tab(&tab_id, headless, &initial_url, width, height)?;
                self.sessions.insert(
                    lease_key,
                    ManagedBrowserSession {
                        tab_id: tab_id.clone(),
                        next_event_seq: 0,
                    },
                );
                Ok((
                    BrowserResponse::SessionOpened {
                        tab_id,
                        current_url,
                    },
                    events,
                ))
            }
            BrowserRequest::Navigate { url } => {
                validate_browser_url(&url, allowed_origins)?;
                let tab_id = self
                    .sessions
                    .get(&lease_key)
                    .ok_or_else(|| {
                        (
                            ExecutorErrorCode::LeaseStale,
                            "no open browser session for this lease".to_owned(),
                        )
                    })?
                    .tab_id
                    .clone();
                let (current_url, title) = self.backend.navigate(&tab_id, &url)?;
                Ok((BrowserResponse::Navigated { current_url, title }, events))
            }
            BrowserRequest::Action { action } => {
                let tab_id = self
                    .sessions
                    .get(&lease_key)
                    .ok_or_else(|| {
                        (
                            ExecutorErrorCode::LeaseStale,
                            "no open browser session for this lease".to_owned(),
                        )
                    })?
                    .tab_id
                    .clone();
                self.backend.perform_action(&tab_id, &action)?;
                Ok((BrowserResponse::Ack, events))
            }
            BrowserRequest::PreviewFrame { max_dimension_px } => {
                let max_dim = max_dimension_px.clamp(1, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
                let tab_id = self
                    .sessions
                    .get(&lease_key)
                    .ok_or_else(|| {
                        (
                            ExecutorErrorCode::LeaseStale,
                            "no open browser session for this lease".to_owned(),
                        )
                    })?
                    .tab_id
                    .clone();
                let frame = self.backend.capture_frame(&tab_id, max_dim)?;
                if frame.width > MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX
                    || frame.height > MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX
                    || frame.bytes.len() > MAX_EXECUTOR_CHUNK_BYTES
                {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "captured frame exceeds size or pixel bounds".to_owned(),
                    ));
                }
                let data_base64 = BASE64.encode(&frame.bytes);
                let session = self.sessions.get_mut(&lease_key).expect("present");
                events.push(ExecutorEvent {
                    channel: channel.clone(),
                    seq: session.next_event_seq,
                    payload: ExecutorEventPayload::BrowserFrame {
                        width: frame.width,
                        height: frame.height,
                        mime: frame.mime.clone(),
                        data_base64: data_base64.clone(),
                    },
                });
                session.next_event_seq += 1;
                Ok((
                    BrowserResponse::PreviewFrame {
                        width: frame.width,
                        height: frame.height,
                        mime: frame.mime,
                        data_base64,
                    },
                    events,
                ))
            }
            BrowserRequest::Revoke { reason } => {
                if let Some(evt) = self.revoke_lease(channel, &reason) {
                    events.push(evt);
                }
                Ok((BrowserResponse::Ack, events))
            }
        }
    }
}

/// Validate a target URL against blocked schemes, blocked metadata hosts,
/// and the lease's explicit origin allowlist.
pub fn validate_browser_url(url: &str, allowed_origins: &[String]) -> AdapterResult<()> {
    let lower = url.trim().to_ascii_lowercase();
    for scheme in BLOCKED_SCHEMES {
        if lower.starts_with(scheme) {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                format!("blocked URL scheme '{scheme}'"),
            ));
        }
    }
    if !(lower.starts_with("https://")
        || lower.starts_with("http://localhost")
        || lower.starts_with("http://127.0.0.1"))
    {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "browser session only permits https:// or loopback http:// URLs".to_owned(),
        ));
    }
    for blocked in BLOCKED_HOSTS {
        if lower.contains(blocked) {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "access to metadata endpoint is forbidden".to_owned(),
            ));
        }
    }
    if !allowed_origins.iter().any(|origin| {
        let normalized = origin.trim_end_matches('/').to_ascii_lowercase();
        lower == normalized || lower.starts_with(&format!("{normalized}/"))
    }) {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "URL origin is outside the lease's allowed_origins".to_owned(),
        ));
    }
    Ok(())
}

/// Candidate browser executable names searched on `PATH`.
const BROWSER_PATH_CANDIDATES: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
];

/// Absolute candidate browser executable paths checked on desktop hosts.
const BROWSER_ABSOLUTE_CANDIDATES: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/google-chrome",
];

struct LocalBrowserProcess {
    child: std::process::Child,
    cdp_port: u16,
    target_id: Option<String>,
    _profile_dir: tempfile::TempDir,
}

/// Real OS-backed Chromium/Chrome headless CDP backend bound strictly to loopback.
///
/// Discovers a local Chromium/Chrome executable (or uses an explicit override),
/// enforces URL scheme, metadata-host, and optional host allowlists, launches an
/// isolated ephemeral profile with `--remote-debugging-address=127.0.0.1`, and
/// cleans up browser processes and temp profiles on stop or drop. Returns
/// [`ExecutorErrorCode::ExecutorUnavailable`] honestly when no browser binary is
/// installed or when WebSocket-only CDP operations are requested.
pub struct LocalBrowserBackend {
    executable_override: Option<std::path::PathBuf>,
    allowed_hosts: Option<Vec<String>>,
    tabs: HashMap<String, LocalBrowserProcess>,
}

impl Default for LocalBrowserBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalBrowserBackend {
    /// Create a backend that auto-discovers a local Chromium/Chrome binary.
    #[must_use]
    pub fn new() -> Self {
        Self {
            executable_override: None,
            allowed_hosts: None,
            tabs: HashMap::new(),
        }
    }

    /// Pin a specific browser executable path (useful for deterministic tests).
    #[must_use]
    pub fn with_executable(mut self, path: std::path::PathBuf) -> Self {
        self.executable_override = Some(path);
        self
    }

    /// Restrict navigation inside the backend to these exact hosts (case-insensitive).
    #[must_use]
    pub fn with_allowed_hosts(mut self, hosts: Vec<String>) -> Self {
        self.allowed_hosts = Some(
            hosts
                .into_iter()
                .map(|h| h.trim().to_ascii_lowercase())
                .filter(|h| !h.is_empty())
                .collect(),
        );
        self
    }

    /// Locate an installed Chromium/Chrome executable on this host.
    #[must_use]
    pub fn discover_executable() -> Option<std::path::PathBuf> {
        for candidate in BROWSER_ABSOLUTE_CANDIDATES {
            let path = std::path::PathBuf::from(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in BROWSER_PATH_CANDIDATES {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
        None
    }

    fn resolve_executable(&self) -> AdapterResult<std::path::PathBuf> {
        match &self.executable_override {
            Some(path) if path.is_file() => Ok(path.clone()),
            Some(path) => Err((
                ExecutorErrorCode::ExecutorUnavailable,
                format!("configured browser executable '{}' does not exist", path.display()),
            )),
            None => Self::discover_executable().ok_or_else(|| {
                (
                    ExecutorErrorCode::ExecutorUnavailable,
                    "no local Chromium/Chrome browser binary installed".to_owned(),
                )
            }),
        }
    }

    fn check_url(&self, url: &str) -> AdapterResult<()> {
        let lower = url.trim().to_ascii_lowercase();
        for scheme in BLOCKED_SCHEMES {
            if lower.starts_with(scheme) {
                return Err((
                    ExecutorErrorCode::PermissionDenied,
                    format!("blocked URL scheme '{scheme}'"),
                ));
            }
        }
        let (is_http, rest) = if let Some(r) = lower.strip_prefix("https://") {
            (false, r)
        } else if let Some(r) = lower.strip_prefix("http://") {
            (true, r)
        } else {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "browser session only permits https:// or loopback http:// URLs".to_owned(),
            ));
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = if authority.starts_with('[') {
            authority
                .split(']')
                .next()
                .map(|h| format!("{h}]"))
                .unwrap_or_default()
        } else {
            authority.split(':').next().unwrap_or_default().to_owned()
        };
        if host.is_empty() {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "browser URL is missing a valid host".to_owned(),
            ));
        }
        if is_http && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "browser session only permits https:// or loopback http:// URLs".to_owned(),
            ));
        }
        if BLOCKED_HOSTS.iter().any(|blocked| host == *blocked) {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "access to metadata endpoint is forbidden".to_owned(),
            ));
        }
        if let Some(allowed) = &self.allowed_hosts
            && !allowed.iter().any(|entry| entry == &host)
        {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                format!("browser host '{host}' is not in the backend host allowlist"),
            ));
        }
        Ok(())
    }

    fn wait_for_cdp_port(
        child: &mut std::process::Child,
        profile_dir: &std::path::Path,
        timeout: std::time::Duration,
    ) -> AdapterResult<u16> {
        let port_file = profile_dir.join("DevToolsActivePort");
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            if let Ok(content) = std::fs::read_to_string(&port_file)
                && let Some(first_line) = content.lines().next()
                && let Ok(port) = first_line.trim().parse::<u16>()
                && port > 0
            {
                return Ok(port);
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err((
                    ExecutorErrorCode::HostUnavailable,
                    format!("browser exited before publishing DevTools port ({status})"),
                ));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err((
            ExecutorErrorCode::HostUnavailable,
            "timed out waiting for browser DevToolsActivePort".to_owned(),
        ))
    }

    fn cdp_http(port: u16, method: &str, path: &str) -> AdapterResult<String> {
        use std::io::{Read as _, Write as _};
        use std::net::{Ipv4Addr, SocketAddr, TcpStream};

        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut stream = TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2))
            .map_err(|err| {
                (
                    ExecutorErrorCode::HostUnavailable,
                    format!("failed connecting to loopback CDP port {port}: {err}"),
                )
            })?;
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
        let request = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).map_err(|err| {
            (
                ExecutorErrorCode::HostUnavailable,
                format!("failed sending CDP request: {err}"),
            )
        })?;
        let mut buf = Vec::new();
        stream
            .take(MAX_EXECUTOR_CHUNK_BYTES as u64)
            .read_to_end(&mut buf)
            .map_err(|err| {
                (
                    ExecutorErrorCode::HostUnavailable,
                    format!("failed reading CDP response: {err}"),
                )
            })?;
        let raw = String::from_utf8_lossy(&buf);
        let body = raw
            .split_once("\r\n\r\n")
            .map_or(raw.as_ref(), |(_, b)| b);
        Ok(body.to_owned())
    }

    fn percent_encode_query(url: &str) -> String {
        let mut out = String::with_capacity(url.len());
        for byte in url.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                out.push(byte as char);
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        out
    }
}

impl Drop for LocalBrowserBackend {
    fn drop(&mut self) {
        let ids: Vec<String> = self.tabs.keys().cloned().collect();
        for id in ids {
            let _ = self.close_tab(&id);
        }
    }
}

impl BrowserBackend for LocalBrowserBackend {
    fn open_tab(
        &mut self,
        tab_id: &str,
        headless: bool,
        initial_url: &str,
        width: u32,
        height: u32,
    ) -> AdapterResult<String> {
        self.check_url(initial_url)?;
        let exe = self.resolve_executable()?;
        let profile_dir = tempfile::tempdir().map_err(|err| {
            (
                ExecutorErrorCode::HostUnavailable,
                format!("failed creating ephemeral browser profile dir: {err}"),
            )
        })?;

        let mut cmd = std::process::Command::new(exe);
        if headless {
            cmd.arg("--headless=new");
        }
        cmd.arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-gpu")
            .arg("--disable-background-networking")
            .arg("--disable-extensions")
            .arg(format!("--user-data-dir={}", profile_dir.path().display()))
            .arg("--remote-debugging-address=127.0.0.1")
            .arg("--remote-debugging-port=0")
            .arg(format!("--window-size={width},{height}"))
            .arg(initial_url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());

        let mut child = cmd.spawn().map_err(|err| {
            (
                ExecutorErrorCode::ExecutorUnavailable,
                format!("failed launching browser process: {err}"),
            )
        })?;

        let cdp_port = match Self::wait_for_cdp_port(
            &mut child,
            profile_dir.path(),
            std::time::Duration::from_secs(5),
        ) {
            Ok(port) => port,
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err);
            }
        };

        let target_id = Self::cdp_http(cdp_port, "GET", "/json/list")
            .ok()
            .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
            .and_then(|val| val.as_array().and_then(|arr| arr.first()).cloned())
            .and_then(|entry| entry.get("id").and_then(serde_json::Value::as_str).map(str::to_owned));

        self.tabs.insert(
            tab_id.to_owned(),
            LocalBrowserProcess {
                child,
                cdp_port,
                target_id,
                _profile_dir: profile_dir,
            },
        );
        Ok(initial_url.to_owned())
    }

    fn navigate(&mut self, tab_id: &str, url: &str) -> AdapterResult<(String, String)> {
        self.check_url(url)?;
        let proc = self.tabs.get_mut(tab_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            )
        })?;
        let encoded = Self::percent_encode_query(url);
        let body = Self::cdp_http(proc.cdp_port, "PUT", &format!("/json/new?{encoded}"))?;
        let parsed: serde_json::Value = serde_json::from_str(&body).map_err(|err| {
            (
                ExecutorErrorCode::HostUnavailable,
                format!("invalid CDP /json/new response: {err}"),
            )
        })?;
        let new_id = parsed
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let title = parsed
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if let Some(old_id) = proc.target_id.take() {
            let _ = Self::cdp_http(proc.cdp_port, "GET", &format!("/json/close/{old_id}"));
        }
        proc.target_id = new_id;
        Ok((url.to_owned(), title))
    }

    fn perform_action(&mut self, tab_id: &str, _action: &BrowserActionKind) -> AdapterResult<()> {
        if !self.tabs.contains_key(tab_id) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            ));
        }
        Err((
            ExecutorErrorCode::ExecutorUnavailable,
            "CDP WebSocket input dispatch is not yet wired in LocalBrowserBackend".to_owned(),
        ))
    }

    fn capture_frame(
        &mut self,
        tab_id: &str,
        _max_dimension_px: u32,
    ) -> AdapterResult<CapturedFrame> {
        if !self.tabs.contains_key(tab_id) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "browser tab is closed".to_owned(),
            ));
        }
        Err((
            ExecutorErrorCode::ExecutorUnavailable,
            "CDP Page.captureScreenshot is not yet wired in LocalBrowserBackend".to_owned(),
        ))
    }

    fn close_tab(&mut self, tab_id: &str) -> AdapterResult<()> {
        if let Some(mut proc) = self.tabs.remove(tab_id) {
            if let Some(target_id) = proc.target_id.take() {
                let _ = Self::cdp_http(proc.cdp_port, "GET", &format!("/json/close/{target_id}"));
            }
            let _ = proc.child.kill();
            let _ = proc.child.wait();
        }
        Ok(())
    }
}

#[cfg(test)]
mod local_browser_tests {
    use super::*;

    #[test]
    fn local_browser_reports_unavailable_when_binary_missing() {
        let mut backend = LocalBrowserBackend::new()
            .with_executable(std::path::PathBuf::from("/nonexistent/chromium-xyz"));
        let err = backend
            .open_tab("tab-1", true, "https://example.com", 800, 600)
            .expect_err("missing binary must return ExecutorUnavailable");
        assert_eq!(err.0, ExecutorErrorCode::ExecutorUnavailable);
    }

    #[test]
    fn local_browser_enforces_host_allowlist_before_launch() {
        let mut backend = LocalBrowserBackend::new()
            .with_allowed_hosts(vec!["allowed.example".to_owned()])
            .with_executable(std::path::PathBuf::from("/nonexistent/chromium-xyz"));
        let err = backend
            .open_tab("tab-1", true, "https://denied.example/path", 800, 600)
            .expect_err("disallowed host must fail");
        assert_eq!(err.0, ExecutorErrorCode::PermissionDenied);

        let err = backend
            .open_tab("tab-2", true, "http://localhost.evil.com/path", 800, 600)
            .expect_err("spoofed localhost host must fail");
        assert_eq!(err.0, ExecutorErrorCode::PermissionDenied);
    }
}
