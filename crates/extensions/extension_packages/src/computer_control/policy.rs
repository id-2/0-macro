//! Protected-surface policy for `rox.computer-control` (D24).
//!
//! Implements all 10 rules and the 7-step decision order from
//! `proposals/A20/D24-protected-surfaces.json`. Deny always wins over any
//! lease, grant, or setting. Evaluated twice: once in the host service before
//! dispatch and again inside the `desktop-cua` executor adapter.

use serde::{Deserialize, Serialize};

/// Canonical owner tag for any window belonging to Rox or its CUA helper.
pub const ROX_PROCESS_TREE_OWNER: &str = "rox-process-tree";

const OS_AUTH_MACOS: &[&str] = &[
    "com.apple.loginwindow",
    "com.apple.SecurityAgent",
    "com.apple.CoreServicesUIAgent",
    "com.apple.LocalAuthentication.UIAgent",
    "com.apple.ScreenSaver.Engine",
    "com.apple.screensaver",
    "com.apple.authenticationservices",
];

const OS_AUTH_LINUX: &[&str] = &[
    "org.freedesktop.policykit",
    "org.gnome.shell.lock",
    "gdm-session-worker",
    "sddm-greeter",
];

const OS_CONSENT_MACOS: &[&str] = &[
    "com.apple.UserNotificationCenter",
    "com.apple.systempreferences",
    "com.apple.Passwords-Settings.extension",
];

const OWN_APP_OWNERS: &[&str] = &[
    ROX_PROCESS_TREE_OWNER,
    "com.macro.passwords",
    "com.rox.passwords",
    "rox-extension-consent",
    "rox-tool-approval",
    "com.macro.consent",
];

const PASSWORD_MANAGERS_MACOS: &[&str] = &[
    "com.apple.Passwords",
    "com.apple.keychainaccess",
    "com.1password.1password",
    "com.agilebits.onepassword7",
    "com.bitwarden.desktop",
    "com.lastpass.LastPass",
    "com.dashlane.dashlanephonefinal",
    "org.keepassxc.keepassxc",
    "me.proton.pass.electron",
    "com.nordpass.macos.beta",
];

/// Hard-denied bundle substrings aligned with `roxd::executor::desktop_cua`.
const DENIED_BUNDLE_SUBSTRINGS: &[&str] = &[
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
    "com.apple.loginwindow",
    "com.apple.securityagent",
    "com.apple.coreservicesuiagent",
    "com.apple.screensaver",
    "com.apple.authenticationservices",
    "org.freedesktop.policykit",
    "org.gnome.shell.lock",
    "gdm-session-worker",
    "sddm-greeter",
    "rox-extension-consent",
    "rox-tool-approval",
    "com.macro.consent",
];

/// Hard-denied window title substrings aligned with `roxd::executor::desktop_cua`.
const DENIED_TITLE_PATTERNS: &[&str] = &[
    "passwords",
    "keychain",
    "1password",
    "bitwarden",
    "keepass",
    "secret vault",
    "пароли",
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
    "rox consent",
    "extension consent",
    "extension permission",
    "approve tool",
    "grant permission",
    "tool approval",
    "подтверждение разрешения",
    "согласие на расширение",
];

const OS_AUTH_WINDOWS: &[&str] = &[
    "LogonUI.exe",
    "consent.exe",
    "CredentialUIBroker.exe",
    "LockApp.exe",
    "Winlogon",
];

const OS_CONSENT_WINDOWS: &[&str] = &["SystemSettings.exe"];
const OS_CONSENT_WINDOWS_AUMID_PREFIX: &str = "windows.immersivecontrolpanel";

const PASSWORD_MANAGERS_WINDOWS: &[&str] = &[
    "1Password.exe",
    "Bitwarden.exe",
    "KeePass.exe",
    "KeePassXC.exe",
    "Dashlane.exe",
    "LastPass.exe",
    "NordPass.exe",
    "ProtonPass.exe",
];

/// Descriptor of a desktop window evaluated against the protected-surface policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopWindow {
    pub id: String,
    /// macOS bundle ID, Windows process name/AUMID, or `rox-process-tree`.
    pub owner: String,
    pub title: String,
    pub pid: u32,
    pub process_start_ms: u64,
    pub focused_secure_field: bool,
}

/// Typed operation class checked by the policy engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceOp {
    List,
    ObserveTree,
    Capture,
    Input,
}

/// Lease status observed at evaluation time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseMatch {
    NotSelected,
    Active,
    Revoked,
    Expired,
}

/// Error codes aligned with D24 localization keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyDenial {
    pub code: &'static str,
    pub rule_id: &'static str,
}

/// Returns the matching protected-surface rule ID if `owner` is strictly excluded.
pub fn protected_owner_rule(owner: &str, extra_protected_apps: &[String]) -> Option<&'static str> {
    if OWN_APP_OWNERS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("own-app");
    }
    if OS_AUTH_MACOS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("os-auth-macos");
    }
    if OS_AUTH_LINUX
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("os-auth-linux");
    }
    if OS_CONSENT_MACOS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("os-consent-macos");
    }
    let owner_lower = owner.to_ascii_lowercase();
    if PASSWORD_MANAGERS_MACOS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
        || owner_lower.contains("com.1password")
        || owner_lower.contains("com.agilebits.onepassword")
        || owner_lower.contains("com.bitwarden")
        || owner_lower.contains("org.keepassxc")
        || owner_lower.contains("com.lastpass")
        || owner_lower.contains("com.dashlane")
    {
        return Some("password-managers-macos");
    }
    if OS_AUTH_WINDOWS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("os-auth-windows");
    }
    if OS_CONSENT_WINDOWS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
        || owner_lower.starts_with(OS_CONSENT_WINDOWS_AUMID_PREFIX)
    {
        return Some("os-consent-windows");
    }
    if PASSWORD_MANAGERS_WINDOWS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(owner))
    {
        return Some("password-managers-windows");
    }
    if extra_protected_apps
        .iter()
        .any(|entry| !entry.is_empty() && entry.eq_ignore_ascii_case(owner))
    {
        return Some("org-extra");
    }
    None
}

/// Evaluate the immutable hard deny-list aligned with `roxd::executor::desktop_cua`.
///
/// Returns `Some(rule_id)` when either `app_bundle_id` or `window_title` is forbidden.
pub fn check_hard_deny_list(app_bundle_id: &str, window_title: &str) -> Option<&'static str> {
    let bundle_lower = app_bundle_id.to_ascii_lowercase();
    for denied in DENIED_BUNDLE_SUBSTRINGS {
        if bundle_lower.contains(denied) {
            return Some("roxd-hard-deny-bundle");
        }
    }
    let title_lower = window_title.to_ascii_lowercase();
    for pattern in DENIED_TITLE_PATTERNS {
        if title_lower.contains(pattern) {
            return Some("roxd-hard-deny-title");
        }
    }
    None
}

/// Evaluates the strict 7-step decision order.
pub fn evaluate_surface(
    session_locked: bool,
    window: &DesktopWindow,
    lease_match: LeaseMatch,
    op: SurfaceOp,
    extra_protected_apps: &[String],
) -> Result<(), PolicyDenial> {
    // 1. Session locked -> deny SESSION_LOCKED
    if session_locked {
        return Err(PolicyDenial {
            code: "SESSION_LOCKED",
            rule_id: "session-locked",
        });
    }
    // 2 & 3. Rox process tree or protected app -> deny PROTECTED_SURFACE (even if in lease!)
    if let Some(rule_id) = protected_owner_rule(&window.owner, extra_protected_apps) {
        return Err(PolicyDenial {
            code: "PROTECTED_SURFACE",
            rule_id,
        });
    }
    // 4 & 5. Window selection and lease state
    match lease_match {
        LeaseMatch::NotSelected => {
            return Err(PolicyDenial {
                code: "WINDOW_NOT_SELECTED",
                rule_id: "unselected",
            });
        }
        LeaseMatch::Revoked => {
            return Err(PolicyDenial {
                code: "LEASE_REVOKED",
                rule_id: "lease-revoked",
            });
        }
        LeaseMatch::Expired => {
            return Err(PolicyDenial {
                code: "LEASE_EXPIRED",
                rule_id: "lease-expired",
            });
        }
        LeaseMatch::Active => {}
    }
    // 6. Input request while a secure text field has focus -> deny SECURE_FIELD_FOCUSED
    if op == SurfaceOp::Input && window.focused_secure_field {
        return Err(PolicyDenial {
            code: "SECURE_FIELD_FOCUSED",
            rule_id: "secure-field",
        });
    }
    // 7. Allowed (callers must still strip secure field values and blackout capture bounds)
    Ok(())
}

/// Accessibility node returned by `observe.tree`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxNode {
    pub id: String,
    pub role: String,
    pub subrole: Option<String>,
    pub is_password: bool,
    pub label: String,
    pub value: Option<String>,
    pub bounds: Rect,
}

/// Window-local rectangle used to mask secure fields in screenshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl AxNode {
    /// True when the node represents a password or secure text field on macOS or Windows.
    pub fn is_secure_field(&self) -> bool {
        self.is_password || self.subrole.as_deref() == Some("AXSecureTextField")
    }
}

/// Removes all values from secure text fields before returning tree data.
pub fn redact_tree(nodes: &[AxNode]) -> Vec<AxNode> {
    nodes
        .iter()
        .map(|node| {
            let mut copy = node.clone();
            if copy.is_secure_field() {
                copy.value = None;
            }
            copy
        })
        .collect()
}

/// Collects bounding rectangles of all secure text fields to black out on capture.
pub fn secure_field_bounds(nodes: &[AxNode]) -> Vec<Rect> {
    nodes
        .iter()
        .filter(|node| node.is_secure_field())
        .map(|node| node.bounds)
        .collect()
}
