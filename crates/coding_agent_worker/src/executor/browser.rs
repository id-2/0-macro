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

use agent_runtime_protocol::domain::schema::executor::{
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
