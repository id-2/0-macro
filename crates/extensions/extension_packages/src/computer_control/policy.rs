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
    "com.apple.LocalAuthentication.UIAgent",
    "com.apple.ScreenSaver.Engine",
];

const OS_CONSENT_MACOS: &[&str] = &[
    "com.apple.UserNotificationCenter",
    "com.apple.systempreferences",
    "com.apple.Passwords-Settings.extension",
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
    if owner == ROX_PROCESS_TREE_OWNER {
        return Some("own-app");
    }
    if OS_AUTH_MACOS.contains(&owner) {
        return Some("os-auth-macos");
    }
    if OS_CONSENT_MACOS.contains(&owner) {
        return Some("os-consent-macos");
    }
    if PASSWORD_MANAGERS_MACOS.contains(&owner) {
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
        || owner
            .to_ascii_lowercase()
            .starts_with(OS_CONSENT_WINDOWS_AUMID_PREFIX)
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
