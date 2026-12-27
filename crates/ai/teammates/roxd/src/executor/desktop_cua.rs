//! Scoped desktop window control adapter (`desktop-cua`; D24).
//!
//! Enforces an immutable, compile-time **hard deny-list** evaluated before
//! attaching, capturing any snapshot, or sending any input:
//! - Passwords & credential vaults (Rox Passwords, Keychain Access, 1Password,
//!   Bitwarden, KeePassXC, etc.).
//! - OS & app login / lock / elevation / Touch ID screens (`loginwindow`,
//!   `SecurityAgent`, `CoreServicesUIAgent`, `ScreenSaverEngine`, `polkit`, etc.).
//! - Rox consent & tool approval dialogs (`rox-extension-consent`,
//!   `rox-tool-approval`, permission prompt dialogs).
//! - Any unselected window (window id or bundle id does not match the lease's
//!   bound `SelectedWindow`, or OS focus shifted away from the bound window).

use std::collections::HashMap;

use agent_runtime_protocol_core::schema::executor::{
    DesktopCuaRequest, DesktopCuaResponse, DesktopInputAction, ExecutorErrorCode, ExecutorEvent,
    ExecutorEventPayload, LeaseChannelAddress, LeaseKey, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX,
    MAX_EXECUTOR_CHUNK_BYTES,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Hard-denied application bundle identifiers (case-insensitive substring match).
const DENIED_BUNDLE_IDS: &[&str] = &[
    // Passwords & vaults
    "com.macro.passwords",
    "com.rox.passwords",
    "com.apple.keychainaccess",
    "com.apple.passwords",
    "com.1password",
    "com.agilebits.onepassword",
    "com.bitwarden",
    "org.keepassxc",
    "com.lastpass",
    "com.dashlane",
    // Login, lock, authentication & privilege elevation
    "com.apple.loginwindow",
    "com.apple.securityagent",
    "com.apple.coreservicesuiagent",
    "com.apple.screensaver",
    "com.apple.authenticationservices",
    "org.freedesktop.policykit",
    "org.gnome.shell.lock",
    "gdm-session-worker",
    "sddm-greeter",
    // Rox consent & approval surfaces
    "rox-extension-consent",
    "rox-tool-approval",
    "com.macro.consent",
];

/// Hard-denied window title keywords (case-insensitive substring match).
const DENIED_TITLE_PATTERNS: &[&str] = &[
    // Passwords & vaults
    "passwords",
    "keychain",
    "1password",
    "bitwarden",
    "keepass",
    "secret vault",
    "пароли",
    // Login / lock / elevation
    "login",
    "log in",
    "sign in",
    "lock screen",
    "screen lock",
    "touch id",
    "authenticate",
    "authorization required",
    "sudo",
    "вход в систему",
    // Rox consent & permission dialogs
    "rox consent",
    "extension consent",
    "extension permission",
    "approve tool",
    "grant permission",
    "tool approval",
    "подтверждение разрешения",
    "согласие на расширение",
];

/// Immutable live metadata about a desktop window observed from the OS window manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowInfo {
    /// Window identifier.
    pub window_id: String,
    /// Owning application bundle or executable identifier.
    pub app_bundle_id: String,
    /// Current window title.
    pub window_title: String,
    /// Whether this window is currently focused and unobstructed.
    pub is_focused: bool,
    /// Client width in pixels.
    pub width: u32,
    /// Client height in pixels.
    pub height: u32,
}

/// Abstract OS desktop window backend.
pub trait DesktopWindowBackend: Send + Sync {
    /// Inspect live window metadata from the OS window manager.
    fn inspect_window(&self, window_id: &str) -> Option<DesktopWindowInfo>;

    /// Capture a bounded snapshot of `window_id`.
    fn capture_window(
        &mut self,
        window_id: &str,
        max_dimension_px: u32,
    ) -> AdapterResult<(u32, u32, Vec<u8>)>;

    /// Send an input action strictly to `window_id`.
    fn send_input(&mut self, window_id: &str, action: &DesktopInputAction) -> AdapterResult<()>;
}

/// Deterministic in-memory desktop window backend for offline tests.
#[derive(Debug, Default)]
pub struct InMemoryDesktopWindowBackend {
    /// Simulated OS windows keyed by `window_id`.
    pub windows: HashMap<String, DesktopWindowInfo>,
    /// Recorded input actions actually delivered (`(window_id, action)`).
    pub delivered_inputs: Vec<(String, DesktopInputAction)>,
    /// Recorded snapshots actually captured (`window_id`).
    pub captured_snapshots: Vec<String>,
}

impl DesktopWindowBackend for InMemoryDesktopWindowBackend {
    fn inspect_window(&self, window_id: &str) -> Option<DesktopWindowInfo> {
        self.windows.get(window_id).cloned()
    }

    fn capture_window(
        &mut self,
        window_id: &str,
        max_dimension_px: u32,
    ) -> AdapterResult<(u32, u32, Vec<u8>)> {
        let info = self.windows.get(window_id).ok_or_else(|| {
            (
                ExecutorErrorCode::HostUnavailable,
                "window no longer exists".to_owned(),
            )
        })?;
        self.captured_snapshots.push(window_id.to_owned());
        let max_dim = max_dimension_px.min(MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
        Ok((
            info.width.min(max_dim),
            info.height.min(max_dim),
            vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        ))
    }

    fn send_input(&mut self, window_id: &str, action: &DesktopInputAction) -> AdapterResult<()> {
        if !self.windows.contains_key(window_id) {
            return Err((
                ExecutorErrorCode::HostUnavailable,
                "window no longer exists".to_owned(),
            ));
        }
        self.delivered_inputs
            .push((window_id.to_owned(), action.clone()));
        Ok(())
    }
}

/// Evaluate the immutable hard deny-list against `app_bundle_id` and `window_title`.
///
/// Returns `Some(reason)` when the window is forbidden.
#[must_use]
pub fn check_hard_deny_list(app_bundle_id: &str, window_title: &str) -> Option<&'static str> {
    let bundle_lower = app_bundle_id.to_ascii_lowercase();
    for denied in DENIED_BUNDLE_IDS {
        if bundle_lower.contains(denied) {
            return Some("window application is on the immutable CUA hard deny-list");
        }
    }
    let title_lower = window_title.to_ascii_lowercase();
    for pattern in DENIED_TITLE_PATTERNS {
        if title_lower.contains(pattern) {
            return Some("window title matches the immutable CUA hard deny-list");
        }
    }
    None
}

#[derive(Debug)]
struct BoundDesktopWindow {
    window_id: String,
    app_bundle_id: String,
    next_event_seq: u64,
}

/// Scoped desktop CUA adapter.
pub struct DesktopCuaAdapter<B: DesktopWindowBackend = InMemoryDesktopWindowBackend> {
    backend: B,
    bound: HashMap<LeaseKey, BoundDesktopWindow>,
}

impl<B: DesktopWindowBackend> DesktopCuaAdapter<B> {
    /// Create a new scoped desktop CUA adapter.
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            bound: HashMap::new(),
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

    /// Release any window bound to `lease_key`.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        self.bound.remove(lease_key);
    }

    /// Execute one desktop CUA request strictly within the lease's `SelectedWindow`
    /// and immutable hard deny-list.
    pub fn execute(
        &mut self,
        channel: &LeaseChannelAddress,
        selected_window_id: &str,
        selected_app_bundle_id: &str,
        request: DesktopCuaRequest,
    ) -> AdapterResult<(DesktopCuaResponse, Vec<ExecutorEvent>)> {
        let lease_key = channel.lease_key();
        let mut events = Vec::new();

        match request {
            DesktopCuaRequest::AttachWindow {
                window_id,
                app_bundle_id,
                window_title,
            } => {
                // First reject unselected windows immediately.
                if window_id != selected_window_id || app_bundle_id != selected_app_bundle_id {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "unselected window is forbidden by desktop-cua scope".to_owned(),
                    ));
                }
                // Check caller-provided metadata against the hard deny-list.
                if let Some(reason) = check_hard_deny_list(&app_bundle_id, &window_title) {
                    return Err((ExecutorErrorCode::PermissionDenied, reason.to_owned()));
                }
                // Independently verify live OS window metadata (title/bundle may have changed).
                let live = self.backend.inspect_window(&window_id).ok_or_else(|| {
                    (
                        ExecutorErrorCode::HostUnavailable,
                        "selected window does not exist".to_owned(),
                    )
                })?;
                if live.app_bundle_id != selected_app_bundle_id {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "live window bundle id does not match selected window".to_owned(),
                    ));
                }
                if let Some(reason) = check_hard_deny_list(&live.app_bundle_id, &live.window_title)
                {
                    return Err((ExecutorErrorCode::PermissionDenied, reason.to_owned()));
                }

                self.bound.insert(
                    lease_key,
                    BoundDesktopWindow {
                        window_id: window_id.clone(),
                        app_bundle_id: app_bundle_id.clone(),
                        next_event_seq: 0,
                    },
                );
                Ok((
                    DesktopCuaResponse::Attached {
                        window_id,
                        app_bundle_id,
                    },
                    events,
                ))
            }
            DesktopCuaRequest::Snapshot {
                window_id,
                max_dimension_px,
            } => {
                let live = self.verify_bound_and_allowed(
                    channel,
                    &lease_key,
                    selected_window_id,
                    &window_id,
                    &mut events,
                )?;
                let max_dim = max_dimension_px.clamp(1, MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX);
                let (width, height, bytes) =
                    self.backend.capture_window(&live.window_id, max_dim)?;
                if bytes.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "window snapshot exceeds 256 KiB bound".to_owned(),
                    ));
                }
                Ok((
                    DesktopCuaResponse::Snapshot {
                        width,
                        height,
                        mime: "image/png".to_owned(),
                        data_base64: BASE64.encode(&bytes),
                    },
                    events,
                ))
            }
            DesktopCuaRequest::InputAction { window_id, action } => {
                let live = self.verify_bound_and_allowed(
                    channel,
                    &lease_key,
                    selected_window_id,
                    &window_id,
                    &mut events,
                )?;
                self.backend.send_input(&live.window_id, &action)?;
                Ok((DesktopCuaResponse::Ack, events))
            }
            DesktopCuaRequest::ReleaseWindow => {
                self.bound.remove(&lease_key);
                Ok((DesktopCuaResponse::Ack, events))
            }
        }
    }

    fn verify_bound_and_allowed(
        &mut self,
        channel: &LeaseChannelAddress,
        lease_key: &LeaseKey,
        selected_window_id: &str,
        requested_window_id: &str,
        events: &mut Vec<ExecutorEvent>,
    ) -> AdapterResult<DesktopWindowInfo> {
        if requested_window_id != selected_window_id {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "cannot act on unselected window".to_owned(),
            ));
        }
        let bound = self.bound.get_mut(lease_key).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "window is not attached on this lease".to_owned(),
            )
        })?;
        if bound.window_id != requested_window_id {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "requested window does not match bound window".to_owned(),
            ));
        }
        let live = self
            .backend
            .inspect_window(&bound.window_id)
            .ok_or_else(|| {
                (
                    ExecutorErrorCode::HostUnavailable,
                    "bound window was closed".to_owned(),
                )
            })?;
        if live.app_bundle_id != bound.app_bundle_id {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "window bundle id changed".to_owned(),
            ));
        }
        if let Some(reason) = check_hard_deny_list(&live.app_bundle_id, &live.window_title) {
            return Err((ExecutorErrorCode::PermissionDenied, reason.to_owned()));
        }
        if !live.is_focused {
            let seq = bound.next_event_seq;
            bound.next_event_seq += 1;
            events.push(ExecutorEvent {
                channel: channel.clone(),
                seq,
                payload: ExecutorEventPayload::DesktopWindowFocusLost {
                    window_id: live.window_id.clone(),
                },
            });
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "bound window lost focus; refusing input/snapshot".to_owned(),
            ));
        }
        Ok(live)
    }
}

/// Platform OS permission state reported by [`PlatformDesktopWindowBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopPermissionStatus {
    /// Whether this OS platform has a native desktop window backend.
    pub platform_supported: bool,
    /// Whether OS Accessibility / input permission is currently granted.
    pub accessibility_granted: bool,
    /// Whether OS Screen Recording / window capture permission is currently granted.
    pub screen_recording_granted: bool,
    /// Human-readable status or remediation detail.
    pub detail: String,
}

/// Constant read-only JXA probe returning permissions and on-screen windows as JSON.
#[cfg(target_os = "macos")]
const MACOS_WINDOW_PROBE_JXA: &str = r#"ObjC.import('CoreGraphics');
ObjC.import('ApplicationServices');
const axTrusted = Boolean($.AXIsProcessTrusted());
let screenGranted = false;
try { screenGranted = Boolean($.CGPreflightScreenCaptureAccess()); } catch (_e) { screenGranted = false; }
const listRef = $.CGWindowListCopyWindowInfo(1 | 16, 0);
const windows = [];
if (listRef) {
  const arr = ObjC.deepUnwrap(listRef) || [];
  for (const w of arr) {
    if ((w.kCGWindowLayer || 0) !== 0) continue;
    const owner = String(w.kCGWindowOwnerName || '');
    const title = String(w.kCGWindowName || '');
    const id = String(w.kCGWindowNumber || '');
    const bounds = w.kCGWindowBounds || {};
    if (!id) continue;
    windows.push({
      window_id: id,
      app_bundle_id: owner,
      window_title: title,
      width: Math.max(0, Math.round(Number(bounds.Width || 0))),
      height: Math.max(0, Math.round(Number(bounds.Height || 0))),
    });
  }
}
JSON.stringify({ ax_trusted: axTrusted, screen_granted: screenGranted, windows });
"#;

/// OS-backed desktop window inspection backend enforcing permission checks and
/// filtering hard-denied password/login/consent windows at enumeration time.
#[derive(Debug, Default)]
pub struct PlatformDesktopWindowBackend;

impl PlatformDesktopWindowBackend {
    /// Create a platform desktop window backend.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Run a read-only probe checking OS Accessibility and Screen Recording permissions.
    #[must_use]
    pub fn check_permissions(&self) -> DesktopPermissionStatus {
        #[cfg(target_os = "macos")]
        {
            match Self::run_macos_probe() {
                Ok(probe) => DesktopPermissionStatus {
                    platform_supported: true,
                    accessibility_granted: probe.ax_trusted,
                    screen_recording_granted: probe.screen_granted,
                    detail: if probe.ax_trusted && probe.screen_granted {
                        "macOS Accessibility and Screen Recording permissions granted".to_owned()
                    } else {
                        "missing macOS Accessibility or Screen Recording permission".to_owned()
                    },
                },
                Err((_, detail)) => DesktopPermissionStatus {
                    platform_supported: true,
                    accessibility_granted: false,
                    screen_recording_granted: false,
                    detail,
                },
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            DesktopPermissionStatus {
                platform_supported: false,
                accessibility_granted: false,
                screen_recording_granted: false,
                detail: "desktop window enumeration helper is unavailable on this OS".to_owned(),
            }
        }
    }

    /// Enumerate visible non-denied desktop windows.
    ///
    /// Hard-denied windows (passwords, vaults, login/lock screens, consent dialogs)
    /// are stripped before returning.
    pub fn enumerate_windows(&self) -> AdapterResult<Vec<DesktopWindowInfo>> {
        #[cfg(target_os = "macos")]
        {
            let probe = Self::run_macos_probe()?;
            let mut out = Vec::new();
            for (idx, w) in probe.windows.into_iter().enumerate() {
                if check_hard_deny_list(&w.app_bundle_id, &w.window_title).is_some() {
                    continue;
                }
                out.push(DesktopWindowInfo {
                    window_id: w.window_id,
                    app_bundle_id: w.app_bundle_id,
                    window_title: w.window_title,
                    is_focused: idx == 0,
                    width: w.width,
                    height: w.height,
                });
            }
            Ok(out)
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "desktop window enumeration helper is unavailable on this OS".to_owned(),
            ))
        }
    }

    #[cfg(target_os = "macos")]
    fn run_macos_probe() -> AdapterResult<MacosProbePayload> {
        let output = std::process::Command::new("/usr/bin/osascript")
            .arg("-l")
            .arg("JavaScript")
            .arg("-e")
            .arg(MACOS_WINDOW_PROBE_JXA)
            .output()
            .map_err(|err| {
                (
                    ExecutorErrorCode::ExecutorUnavailable,
                    format!("osascript window probe unavailable: {err}"),
                )
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err((
                ExecutorErrorCode::ExecutorUnavailable,
                format!("macOS window probe failed: {stderr}"),
            ));
        }
        serde_json::from_slice(&output.stdout).map_err(|err| {
            (
                ExecutorErrorCode::ExecutorUnavailable,
                format!("invalid macOS window probe output: {err}"),
            )
        })
    }
}

#[cfg(target_os = "macos")]
#[derive(serde::Deserialize)]
struct MacosProbePayload {
    ax_trusted: bool,
    screen_granted: bool,
    windows: Vec<MacosProbeWindow>,
}

#[cfg(target_os = "macos")]
#[derive(serde::Deserialize)]
struct MacosProbeWindow {
    window_id: String,
    app_bundle_id: String,
    window_title: String,
    width: u32,
    height: u32,
}

impl DesktopWindowBackend for PlatformDesktopWindowBackend {
    fn inspect_window(&self, window_id: &str) -> Option<DesktopWindowInfo> {
        self.enumerate_windows()
            .ok()?
            .into_iter()
            .find(|w| w.window_id == window_id)
    }

    fn capture_window(
        &mut self,
        window_id: &str,
        _max_dimension_px: u32,
    ) -> AdapterResult<(u32, u32, Vec<u8>)> {
        #[cfg(target_os = "macos")]
        {
            let perms = self.check_permissions();
            if !perms.screen_recording_granted {
                return Err((
                    ExecutorErrorCode::PermissionDenied,
                    "macOS Screen Recording permission is not granted".to_owned(),
                ));
            }
            let win = self.inspect_window(window_id).ok_or_else(|| {
                (
                    ExecutorErrorCode::PermissionDenied,
                    "selected window is unavailable or hard-denied".to_owned(),
                )
            })?;
            let numeric_id: u32 = window_id.parse().map_err(|_| {
                (
                    ExecutorErrorCode::InvalidInput,
                    "macOS window_id must be a numeric CGWindowID".to_owned(),
                )
            })?;
            let temp = tempfile::NamedTempFile::new().map_err(|err| {
                (
                    ExecutorErrorCode::HostUnavailable,
                    format!("failed creating temp capture file: {err}"),
                )
            })?;
            let status = std::process::Command::new("/usr/sbin/screencapture")
                .arg("-l")
                .arg(numeric_id.to_string())
                .arg("-x")
                .arg("-o")
                .arg(temp.path())
                .status()
                .map_err(|err| {
                    (
                        ExecutorErrorCode::ExecutorUnavailable,
                        format!("screencapture helper unavailable: {err}"),
                    )
                })?;
            if !status.success() {
                return Err((
                    ExecutorErrorCode::HostUnavailable,
                    format!("screencapture failed with status {status}"),
                ));
            }
            let bytes = std::fs::read(temp.path()).map_err(|err| {
                (
                    ExecutorErrorCode::HostUnavailable,
                    format!("failed reading window capture: {err}"),
                )
            })?;
            if bytes.len() > MAX_EXECUTOR_CHUNK_BYTES {
                return Err((
                    ExecutorErrorCode::InvalidInput,
                    "window snapshot exceeds 256 KiB bound".to_owned(),
                ));
            }
            Ok((win.width, win.height, bytes))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = window_id;
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "desktop CUA capture helper is unavailable on this OS".to_owned(),
            ))
        }
    }

    fn send_input(&mut self, window_id: &str, _action: &DesktopInputAction) -> AdapterResult<()> {
        #[cfg(target_os = "macos")]
        {
            let perms = self.check_permissions();
            if !perms.accessibility_granted {
                return Err((
                    ExecutorErrorCode::PermissionDenied,
                    "macOS Accessibility permission is not granted".to_owned(),
                ));
            }
            if self.inspect_window(window_id).is_none() {
                return Err((
                    ExecutorErrorCode::PermissionDenied,
                    "selected window is unavailable or hard-denied".to_owned(),
                ));
            }
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "scoped native desktop input helper is not configured".to_owned(),
            ))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = window_id;
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "desktop CUA input helper is unavailable on this OS".to_owned(),
            ))
        }
    }
}

#[cfg(test)]
mod platform_desktop_tests {
    use super::*;

    #[test]
    fn hard_deny_list_filters_passwords_and_login_windows() {
        assert!(check_hard_deny_list("com.apple.loginwindow", "Login").is_some());
        assert!(check_hard_deny_list("com.1password", "Vault").is_some());
        assert!(check_hard_deny_list("com.apple.Notes", "Extension Consent").is_some());
        assert!(check_hard_deny_list("com.apple.TextEdit", "notes.txt").is_none());
    }

    #[test]
    fn platform_backend_reports_honest_status_and_filters_denied() {
        let backend = PlatformDesktopWindowBackend::new();
        let perms = backend.check_permissions();
        #[cfg(target_os = "macos")]
        assert!(perms.platform_supported);
        #[cfg(not(target_os = "macos"))]
        assert!(!perms.platform_supported);

        if let Ok(windows) = backend.enumerate_windows() {
            for win in windows {
                assert!(
                    check_hard_deny_list(&win.app_bundle_id, &win.window_title).is_none(),
                    "denied window leaked from enumeration: {:?}",
                    win
                );
            }
        }
    }
}
