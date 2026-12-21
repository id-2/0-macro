use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const PACKAGE_ID: &str = "rox.agent-browser";
pub const VERSION: &str = "0.1.1";
pub const HANDLERS: &[&str] = &[
    "toolBrowserOpen",
    "toolBrowserRun",
    "toolBrowserPreview",
    "toolBrowserClose",
    "browserAdapter",
    "reconcileSessions",
    "onSessionClosed",
];

pub const MAX_SCRIPT_CHARS: usize = 128_000;
pub const MAX_OUTPUT_CHARS: usize = 160_000;
pub const MAX_PREVIEW_BASE64_CHARS: usize = 700_000;
/// Maximum raw preview frame payload size aligned with `roxd` (256 KiB).
pub const MAX_PREVIEW_RAW_BYTES: usize = 262_144;
/// Maximum preview frame longest side in pixels aligned with `roxd`.
pub const MAX_PREVIEW_LONGEST_SIDE_PX: u32 = 1_568;
pub const IDLE_LIMIT_SECS: u64 = 30 * 60;
pub const HARD_LIMIT_SECS: u64 = 8 * 60 * 60;

/// Blocked URL schemes aligned with `roxd::executor::browser`.
pub const BLOCKED_SCHEMES: &[&str] = &[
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

/// Metadata endpoints always refused regardless of allowlist, aligned with `roxd`.
pub const BLOCKED_HOSTS: &[&str] = &[
    "169.254.169.254",
    "metadata.google.internal",
    "[fd00:ec2::254]",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionState {
    Ready,
    Stopped,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlState {
    Agent,
    User,
    Revoked,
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

impl PreviewFrame {
    /// Validate preview bounds aligned with `roxd::executor::browser`.
    pub fn validate_bounds(&self) -> Result<(), PackageError> {
        if self.width.is_some_and(|w| w > MAX_PREVIEW_LONGEST_SIDE_PX)
            || self.height.is_some_and(|h| h > MAX_PREVIEW_LONGEST_SIDE_PX)
        {
            return Err(PackageError::new(
                "output_too_large",
                "preview frame exceeds 1568px longest side",
            ));
        }
        if self.jpeg_base64.len() > MAX_PREVIEW_BASE64_CHARS {
            return Err(PackageError::new(
                "output_too_large",
                "preview frame exceeds 700000 base64 chars",
            ));
        }
        if let Some(data) = &self.data_base64 {
            if data.len() > MAX_PREVIEW_BASE64_CHARS {
                return Err(PackageError::new(
                    "output_too_large",
                    "preview frame exceeds 700000 base64 chars",
                ));
            }
            use base64::Engine as _;
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| PackageError::new("invalid_input", "invalid base64 preview frame"))?;
            if decoded.len() > MAX_PREVIEW_RAW_BYTES {
                return Err(PackageError::new(
                    "output_too_large",
                    "preview frame exceeds 256 KiB bound",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSessionRecord {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    pub agent_session_id: String,
    pub runtime_id: String,
    pub state: SessionState,
    pub control: ControlState,
    pub current_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub capture_dir: String,
    pub created_at_secs: u64,
    pub last_activity_secs: u64,
    pub expires_at_secs: u64,
    pub last_frame: Option<PreviewFrame>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<AccessibilityRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionRequest {
    pub action: String,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserActionOutcome {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub output_text: String,
    pub frame: PreviewFrame,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<AccessibilityRef>,
}

/// Fail-closed default [`BrowserHost`] used when no browser executor backend is injected.
#[derive(Clone, Debug, Default)]
pub struct UnconfiguredBrowserHost {
    now: u64,
    allowed_hosts: Vec<String>,
}

impl UnconfiguredBrowserHost {
    pub fn new(allowed_hosts: Vec<String>, now_secs: u64) -> Self {
        Self {
            now: now_secs,
            allowed_hosts,
        }
    }
}

impl BrowserHost for UnconfiguredBrowserHost {
    fn now_secs(&self) -> u64 {
        self.now
    }

    fn has_permission(&self, _capability: &str) -> bool {
        false
    }

    fn allowed_hosts(&self) -> Vec<String> {
        self.allowed_hosts.clone()
    }

    fn storage_get(&self, _key: &str) -> Option<Value> {
        None
    }

    fn storage_set(&mut self, _key: &str, _value: Value) -> Result<(), PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }

    fn storage_delete(&mut self, _key: &str) -> Result<(), PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }

    fn storage_list(&self, _prefix: &str) -> Vec<String> {
        Vec::new()
    }

    fn spawn_browser(
        &mut self,
        _runtime_id: &str,
        _initial_url: &str,
    ) -> Result<(String, String, PreviewFrame), PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }

    fn run_cdp_action(
        &mut self,
        _browser_session_id: &str,
        _request: &BrowserActionRequest,
    ) -> Result<BrowserActionOutcome, PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }

    fn capture_preview(&mut self, _browser_session_id: &str) -> Result<PreviewFrame, PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }

    fn stop_browser_and_clean(
        &mut self,
        _browser_session_id: &str,
        _capture_dir: &str,
    ) -> Result<(), PackageError> {
        Err(PackageError::new(
            "executor_unavailable",
            "no browser executor backend is configured",
        ))
    }
}

/// Wire-compatible executor action payload aligned with `roxd`'s `BrowserActionKind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum BrowserExecutorAction {
    #[serde(rename_all = "camelCase")]
    Click { x: u32, y: u32 },
    #[serde(rename_all = "camelCase")]
    TypeText { text: String },
    #[serde(rename_all = "camelCase")]
    Scroll { delta_x: i32, delta_y: i32 },
    #[serde(rename_all = "camelCase")]
    PressKey { key: String },
}

/// Wire-compatible executor request payload aligned with `roxd`'s `BrowserRequest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum BrowserExecutorRequest {
    #[serde(rename_all = "camelCase")]
    OpenSession {
        headless: bool,
        initial_url: String,
        viewport_width: u32,
        viewport_height: u32,
    },
    #[serde(rename_all = "camelCase")]
    Navigate { url: String },
    #[serde(rename_all = "camelCase")]
    Action { action: BrowserExecutorAction },
    #[serde(rename_all = "camelCase")]
    PreviewFrame { max_dimension_px: u32 },
    #[serde(rename_all = "camelCase")]
    Revoke { reason: String },
}

/// Wire-compatible executor response payload aligned with `roxd`'s `BrowserResponse`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum BrowserExecutorResponse {
    #[serde(rename_all = "camelCase")]
    SessionOpened {
        tab_id: String,
        current_url: String,
    },
    #[serde(rename_all = "camelCase")]
    Navigated {
        current_url: String,
        title: String,
    },
    #[serde(rename_all = "camelCase")]
    PreviewFrame {
        width: u32,
        height: u32,
        mime: String,
        data_base64: String,
    },
    Ack,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Host + executor port implemented by the platform runtime adapter.
pub trait BrowserHost {
    fn now_secs(&self) -> u64;
    fn has_permission(&self, capability: &str) -> bool;
    fn allowed_hosts(&self) -> Vec<String>;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Spawn isolated Chromium process group over CDP on `runtime_id`.
    fn spawn_browser(
        &mut self,
        runtime_id: &str,
        initial_url: &str,
    ) -> Result<(String, String, PreviewFrame), PackageError>;

    /// Send one CDP command to an active browser session.
    fn run_cdp_action(
        &mut self,
        browser_session_id: &str,
        request: &BrowserActionRequest,
    ) -> Result<BrowserActionOutcome, PackageError>;

    /// Fetch the latest preview frame from the browser session.
    fn capture_preview(&mut self, browser_session_id: &str) -> Result<PreviewFrame, PackageError>;

    /// Stop the browser process group and remove its temporary capture directory.
    fn stop_browser_and_clean(
        &mut self,
        browser_session_id: &str,
        capture_dir: &str,
    ) -> Result<(), PackageError>;
}

/// Extract host component from an `https://` or loopback `http://` URL and
/// enforce blocked schemes, metadata endpoints, and the explicit allowlist.
pub fn validate_allowed_url(
    raw_url: &str,
    allowed_hosts: &[String],
) -> Result<String, PackageError> {
    let trimmed = raw_url.trim();
    let lower = trimmed.to_ascii_lowercase();
    for scheme in BLOCKED_SCHEMES {
        if lower.starts_with(scheme) {
            return Err(PackageError::new(
                "host_not_allowed",
                format!("blocked URL scheme '{scheme}'"),
            ));
        }
    }
    let (is_http, rest) = if let Some(r) = lower.strip_prefix("https://") {
        (false, r)
    } else if let Some(r) = lower.strip_prefix("http://") {
        (true, r)
    } else {
        return Err(PackageError::new(
            "host_not_allowed",
            "browser session only permits https:// or loopback http:// URLs",
        ));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(PackageError::new(
            "host_not_allowed",
            "URL authority is missing or contains credentials",
        ));
    }
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_owned()
    };
    if host.is_empty() {
        return Err(PackageError::new(
            "host_not_allowed",
            "URL host is missing",
        ));
    }
    if is_http && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        return Err(PackageError::new(
            "host_not_allowed",
            "browser session only permits https:// or loopback http:// URLs",
        ));
    }
    if BLOCKED_HOSTS.iter().any(|blocked| host == *blocked) {
        return Err(PackageError::new(
            "host_not_allowed",
            "access to metadata endpoint is forbidden",
        ));
    }
    let unbracketed = host.trim_start_matches('[').trim_end_matches(']');

    let permitted = allowed_hosts.iter().any(|pattern| {
        let p = pattern.trim().to_ascii_lowercase();
        if p.is_empty() {
            return false;
        }
        if let Some(suffix) = p.strip_prefix("*.") {
            unbracketed.ends_with(&format!(".{suffix}")) && unbracketed.len() > suffix.len() + 1
        } else {
            host == p || unbracketed == p
        }
    });

    if !permitted {
        return Err(PackageError::new(
            "host_not_allowed",
            format!("host '{host}' is not in allowed-hosts"),
        ));
    }
    Ok(trimmed.to_owned())
}

fn session_key(browser_session_id: &str) -> String {
    format!("sessions/{browser_session_id}")
}

fn load_session<H: BrowserHost>(
    host: &H,
    browser_session_id: &str,
) -> Result<BrowserSessionRecord, PackageError> {
    let val = host
        .storage_get(&session_key(browser_session_id))
        .ok_or_else(|| PackageError::new("not_found", "browser session not found"))?;
    serde_json::from_value(val)
        .map_err(|_| PackageError::new("invalid_input", "corrupt browser session record"))
}

fn save_session<H: BrowserHost>(
    host: &mut H,
    record: &BrowserSessionRecord,
) -> Result<(), PackageError> {
    let val = serde_json::to_value(record)
        .map_err(|_| PackageError::new("invalid_input", "failed to serialize session"))?;
    host.storage_set(&session_key(&record.id), val)
}

pub struct AgentBrowser;

impl AgentBrowser {
    pub fn open<H: BrowserHost>(
        host: &mut H,
        caller_session_id: &str,
        runtime_id: &str,
        url: &str,
    ) -> Result<BrowserSessionRecord, PackageError> {
        if !host.has_permission("sessions.read") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.read required",
            ));
        }
        if !host.has_permission("computer.control") {
            return Err(PackageError::new(
                "permission_denied",
                "computer.control required",
            ));
        }
        if !host.has_permission("process.launch") {
            return Err(PackageError::new(
                "permission_denied",
                "process.launch required",
            ));
        }
        if !host.has_permission("network.connect") {
            return Err(PackageError::new(
                "permission_denied",
                "network.connect required",
            ));
        }
        let validated_url = validate_allowed_url(url, &host.allowed_hosts())?;
        let now = host.now_secs();
        let (browser_id, capture_dir, frame) = host.spawn_browser(runtime_id, &validated_url)?;
        frame.validate_bounds()?;
        let record = BrowserSessionRecord {
            id: browser_id.clone(),
            tab_id: Some(browser_id),
            agent_session_id: caller_session_id.to_owned(),
            runtime_id: runtime_id.to_owned(),
            state: SessionState::Ready,
            control: ControlState::Agent,
            current_url: frame.url.clone(),
            title: None,
            capture_dir,
            created_at_secs: now,
            last_activity_secs: now,
            expires_at_secs: now + IDLE_LIMIT_SECS,
            last_frame: Some(frame),
            refs: Vec::new(),
        };
        save_session(host, &record)?;
        Ok(record)
    }

    pub fn run<H: BrowserHost>(
        host: &mut H,
        caller_session_id: &str,
        browser_session_id: &str,
        request: &BrowserActionRequest,
    ) -> Result<BrowserActionOutcome, PackageError> {
        let mut record = load_session(host, browser_session_id)?;
        if record.agent_session_id != caller_session_id {
            return Err(PackageError::new(
                "session_not_owned",
                "session does not belong to this agent session",
            ));
        }
        if record.control == ControlState::Revoked {
            return Err(PackageError::new(
                "control_revoked",
                "user revoked browser control; 0 CDP commands sent",
            ));
        }
        if record.control == ControlState::User {
            return Err(PackageError::new(
                "control_revoked",
                "user took over browser session",
            ));
        }
        let now = host.now_secs();
        if record.state != SessionState::Ready
            || now >= record.expires_at_secs
            || now.saturating_sub(record.created_at_secs) >= HARD_LIMIT_SECS
        {
            return Err(PackageError::new(
                "session_stopped_or_expired",
                "session stopped or expired; open a new session",
            ));
        }
        if !host.has_permission("computer.control") {
            return Err(PackageError::new(
                "permission_revoked",
                "computer.control was revoked",
            ));
        }
        if let Some(val) = &request.value
            && val.len() > MAX_SCRIPT_CHARS
        {
            return Err(PackageError::new(
                "invalid_input",
                "script/value exceeds 128000 chars",
            ));
        }
        if request.action == "navigate" {
            let target_url = request.url.as_deref().ok_or_else(|| {
                PackageError::new("invalid_input", "url is required for navigate action")
            })?;
            validate_allowed_url(target_url, &host.allowed_hosts())?;
        } else if let Some(target_url) = &request.url {
            validate_allowed_url(target_url, &host.allowed_hosts())?;
        }

        let outcome = host.run_cdp_action(browser_session_id, request)?;
        if outcome.output_text.len() > MAX_OUTPUT_CHARS {
            return Err(PackageError::new(
                "output_too_large",
                "output exceeds 160000 chars",
            ));
        }
        outcome.frame.validate_bounds()?;
        record.current_url = outcome.url.clone();
        if outcome.title.is_some() {
            record.title = outcome.title.clone();
        }
        if !outcome.refs.is_empty() {
            record.refs = outcome.refs.clone();
        }
        record.last_activity_secs = now;
        record.expires_at_secs =
            (now + IDLE_LIMIT_SECS).min(record.created_at_secs + HARD_LIMIT_SECS);
        record.last_frame = Some(outcome.frame.clone());
        save_session(host, &record)?;
        Ok(outcome)
    }

    pub fn preview<H: BrowserHost>(
        host: &mut H,
        caller_session_id: &str,
        browser_session_id: &str,
    ) -> Result<PreviewFrame, PackageError> {
        let mut record = load_session(host, browser_session_id)?;
        if record.agent_session_id != caller_session_id {
            return Err(PackageError::new(
                "session_not_owned",
                "session does not belong to this agent session",
            ));
        }
        if record.state != SessionState::Ready {
            return Err(PackageError::new(
                "session_stopped_or_expired",
                "session is not active",
            ));
        }
        let frame = host.capture_preview(browser_session_id)?;
        frame.validate_bounds()?;
        record.current_url = frame.url.clone();
        record.last_frame = Some(frame.clone());
        save_session(host, &record)?;
        Ok(frame)
    }

    pub fn revoke_control<H: BrowserHost>(
        host: &mut H,
        browser_session_id: &str,
    ) -> Result<BrowserSessionRecord, PackageError> {
        let mut record = load_session(host, browser_session_id)?;
        record.control = ControlState::Revoked;
        save_session(host, &record)?;
        Ok(record)
    }

    pub fn take_over<H: BrowserHost>(
        host: &mut H,
        browser_session_id: &str,
    ) -> Result<BrowserSessionRecord, PackageError> {
        let mut record = load_session(host, browser_session_id)?;
        record.control = ControlState::User;
        save_session(host, &record)?;
        Ok(record)
    }

    /// Idempotent close: stops process group, removes capture dir, marks session closed.
    pub fn close<H: BrowserHost>(
        host: &mut H,
        caller_session_id: Option<&str>,
        browser_session_id: &str,
    ) -> Result<BrowserSessionRecord, PackageError> {
        let mut record = load_session(host, browser_session_id)?;
        if let Some(caller) = caller_session_id
            && record.agent_session_id != caller
        {
            return Err(PackageError::new(
                "session_not_owned",
                "session does not belong to this agent session",
            ));
        }
        if record.state == SessionState::Closed {
            return Ok(record);
        }
        host.stop_browser_and_clean(&record.id, &record.capture_dir)?;
        record.state = SessionState::Closed;
        record.control = ControlState::Revoked;
        save_session(host, &record)?;
        Ok(record)
    }

    /// Close all browser sessions owned by `agent_session_id` (on `session.closed`).
    pub fn on_session_closed<H: BrowserHost>(
        host: &mut H,
        agent_session_id: &str,
    ) -> Result<usize, PackageError> {
        let keys = host.storage_list("sessions/");
        let mut closed = 0;
        for key in keys {
            if let Some(val) = host.storage_get(&key)
                && let Ok(record) = serde_json::from_value::<BrowserSessionRecord>(val)
                && record.agent_session_id == agent_session_id
                && record.state != SessionState::Closed
            {
                Self::close(host, None, &record.id)?;
                closed += 1;
            }
        }
        Ok(closed)
    }

    /// Close expired sessions (idle > 30m or lifetime > 8h).
    pub fn reconcile<H: BrowserHost>(host: &mut H) -> Result<usize, PackageError> {
        let now = host.now_secs();
        let keys = host.storage_list("sessions/");
        let mut closed = 0;
        for key in keys {
            if let Some(val) = host.storage_get(&key)
                && let Ok(record) = serde_json::from_value::<BrowserSessionRecord>(val)
                && record.state == SessionState::Ready
                && (now >= record.expires_at_secs
                    || now.saturating_sub(record.created_at_secs) >= HARD_LIMIT_SECS)
            {
                Self::close(host, None, &record.id)?;
                closed += 1;
            }
        }
        Ok(closed)
    }

    /// Stop all active browser sessions on extension disable while retaining records.
    pub fn on_disable<H: BrowserHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("sessions/");
        let mut stopped = 0;
        for key in keys {
            if let Some(val) = host.storage_get(&key)
                && let Ok(record) = serde_json::from_value::<BrowserSessionRecord>(val)
                && record.state != SessionState::Closed
            {
                Self::close(host, None, &record.id)?;
                stopped += 1;
            }
        }
        Ok(stopped)
    }

    /// Full data purge for `delete-data`: stop any remaining sessions and erase all storage keys.
    pub fn delete_data<H: BrowserHost>(host: &mut H) -> Result<usize, PackageError> {
        let _ = Self::on_disable(host)?;
        let keys = host.storage_list("sessions/");
        let mut removed = 0;
        for key in keys {
            host.storage_delete(&key)?;
            removed += 1;
        }
        Ok(removed)
    }

    pub fn diagnose<H: BrowserHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_permission("computer.control") {
            issues.push(DiagnosticIssue {
                code: "missing_computer_control".to_owned(),
                message_key: "diag_missing_control".to_owned(),
            });
        }
        if host.allowed_hosts().is_empty() {
            issues.push(DiagnosticIssue {
                code: "empty_allowed_hosts".to_owned(),
                message_key: "diag_missing_hosts".to_owned(),
            });
        }
        issues
    }

    /// Dispatcher matching manifest `agentTool` contribution ids.
    pub fn dispatch_tool<H: BrowserHost>(
        host: &mut H,
        tool_id: &str,
        caller_session_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        match tool_id {
            "browser-open" => {
                let runtime_id = input
                    .get("runtimeId")
                    .and_then(Value::as_str)
                    .unwrap_or("default-runtime");
                let url = input
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| PackageError::new("invalid_input", "url is required"))?;
                let rec = Self::open(host, caller_session_id, runtime_id, url)?;
                Ok(json!(rec))
            }
            "browser-run" => {
                let bid = input
                    .get("browserSessionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        PackageError::new("invalid_input", "browserSessionId is required")
                    })?;
                let req = BrowserActionRequest {
                    action: input
                        .get("action")
                        .and_then(Value::as_str)
                        .ok_or_else(|| PackageError::new("invalid_input", "action is required"))?
                        .to_owned(),
                    selector: input
                        .get("selector")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    ref_id: input
                        .get("refId")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    value: input
                        .get("value")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    url: input.get("url").and_then(Value::as_str).map(str::to_owned),
                    x: input
                        .get("x")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok()),
                    y: input
                        .get("y")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok()),
                    delta_x: input
                        .get("deltaX")
                        .and_then(Value::as_i64)
                        .and_then(|v| i32::try_from(v).ok()),
                    delta_y: input
                        .get("deltaY")
                        .and_then(Value::as_i64)
                        .and_then(|v| i32::try_from(v).ok()),
                    key: input.get("key").and_then(Value::as_str).map(str::to_owned),
                };
                let outcome = Self::run(host, caller_session_id, bid, &req)?;
                Ok(json!(outcome))
            }
            "browser-preview" => {
                let bid = input
                    .get("browserSessionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        PackageError::new("invalid_input", "browserSessionId is required")
                    })?;
                let frame = Self::preview(host, caller_session_id, bid)?;
                Ok(json!(frame))
            }
            "browser-close" => {
                let bid = input
                    .get("browserSessionId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        PackageError::new("invalid_input", "browserSessionId is required")
                    })?;
                let rec = Self::close(host, Some(caller_session_id), bid)?;
                Ok(json!(rec))
            }
            _ => Err(PackageError::new("not_found", "unknown tool")),
        }
    }

    pub fn session_summary<H: BrowserHost>(host: &H) -> BTreeMap<String, SessionState> {
        let mut out = BTreeMap::new();
        for key in host.storage_list("sessions/") {
            if let Some(val) = host.storage_get(&key)
                && let Ok(record) = serde_json::from_value::<BrowserSessionRecord>(val)
            {
                out.insert(record.id, record.state);
            }
        }
        out
    }
}
