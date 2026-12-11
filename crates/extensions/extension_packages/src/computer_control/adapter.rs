//! `desktop-cua` executor adapter trait, real desktop guard, and deterministic
//! local simulator for `rox.computer-control` (D24).
//!
//! Honest separation:
//! - [`ExecutionMode::RealRuntime`] represents a signed Rox desktop helper on
//!   macOS 14+ or Windows x64.
//! - [`ExecutionMode::Simulated`] is [`SimulatedDesktopCuaExecutor`], used in
//!   tests without OS Accessibility or Screen Recording access.

use crate::computer_control::policy::{
    AxNode, DesktopWindow, LeaseMatch, PolicyDenial, Rect, SurfaceOp, evaluate_surface,
    redact_tree, secure_field_bounds,
};
use crate::provider_cli::ExecutionMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// Typed desktop input actions (no `cua_run_code` arbitrary execution).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputAction {
    Click { target_id: String },
    Type { text: String },
    Key { key: String },
    Scroll { dx: i32, dy: i32 },
    MouseDown { button: String },
    MouseUp { button: String },
}

/// Held mouse/keyboard input tracked per lease so revocation releases everything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldInput {
    pub lease_id: String,
    pub window_id: String,
    pub kind: String,
    pub name: String,
}

/// Per-window screenshot metadata returned by `capture` (never full-screen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowCapture {
    pub window_id: String,
    pub width: u32,
    pub height: u32,
    pub blacked_out_rects: Vec<Rect>,
    pub mode: ExecutionMode,
}

/// Recorded input dispatch inside the simulator (note: never written to audit logs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchedInput {
    pub lease_id: String,
    pub window_id: String,
    pub action: InputAction,
}

/// Errors returned by the `desktop-cua` executor adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdapterError {
    PolicyDenied(PolicyDenial),
    HelperUnavailable,
    OsPermissionMissing,
    UnsupportedPlatform,
    WindowNotFound,
}

/// Adapter interface implemented by the native helper bridge and the test simulator.
pub trait DesktopCuaExecutor: Send + Sync {
    fn mode(&self) -> ExecutionMode;
    fn platform_supported(&self) -> bool;
    fn os_permissions_granted(&self) -> bool;
    fn session_locked(&self) -> bool;
    fn window(&self, window_id: &str) -> Option<DesktopWindow>;
    fn all_windows(&self) -> Vec<DesktopWindow>;
    fn observe_tree(
        &self,
        lease_id: &str,
        window_id: &str,
        extra_protected: &[String],
    ) -> Result<Vec<AxNode>, AdapterError>;
    fn capture_window(
        &self,
        lease_id: &str,
        window_id: &str,
        max_long_edge: u32,
        extra_protected: &[String],
    ) -> Result<WindowCapture, AdapterError>;
    fn dispatch_input(
        &self,
        lease_id: &str,
        window_id: &str,
        action: InputAction,
        extra_protected: &[String],
    ) -> Result<(), AdapterError>;
    fn release_held_inputs(&self, lease_id: &str) -> Result<Vec<HeldInput>, AdapterError>;
}

/// Real desktop runtime guard when no signed Rox helper is connected.
#[derive(Debug)]
pub struct RealDesktopCuaExecutor {
    pub platform_ok: bool,
    pub accessibility_ok: bool,
    pub screen_recording_ok: bool,
}

impl Default for RealDesktopCuaExecutor {
    fn default() -> Self {
        Self {
            platform_ok: cfg!(any(target_os = "macos", target_os = "windows")),
            accessibility_ok: false,
            screen_recording_ok: false,
        }
    }
}

impl DesktopCuaExecutor for RealDesktopCuaExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::RealRuntime
    }

    fn platform_supported(&self) -> bool {
        self.platform_ok
    }

    fn os_permissions_granted(&self) -> bool {
        self.accessibility_ok && self.screen_recording_ok
    }

    fn session_locked(&self) -> bool {
        false
    }

    fn window(&self, _window_id: &str) -> Option<DesktopWindow> {
        None
    }

    fn all_windows(&self) -> Vec<DesktopWindow> {
        Vec::new()
    }

    fn observe_tree(
        &self,
        _lease_id: &str,
        _window_id: &str,
        _extra_protected: &[String],
    ) -> Result<Vec<AxNode>, AdapterError> {
        if !self.platform_ok {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !self.os_permissions_granted() {
            return Err(AdapterError::OsPermissionMissing);
        }
        Err(AdapterError::HelperUnavailable)
    }

    fn capture_window(
        &self,
        _lease_id: &str,
        _window_id: &str,
        _max_long_edge: u32,
        _extra_protected: &[String],
    ) -> Result<WindowCapture, AdapterError> {
        if !self.platform_ok {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !self.os_permissions_granted() {
            return Err(AdapterError::OsPermissionMissing);
        }
        Err(AdapterError::HelperUnavailable)
    }

    fn dispatch_input(
        &self,
        _lease_id: &str,
        _window_id: &str,
        _action: InputAction,
        _extra_protected: &[String],
    ) -> Result<(), AdapterError> {
        if !self.platform_ok {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !self.os_permissions_granted() {
            return Err(AdapterError::OsPermissionMissing);
        }
        Err(AdapterError::HelperUnavailable)
    }

    fn release_held_inputs(&self, _lease_id: &str) -> Result<Vec<HeldInput>, AdapterError> {
        Ok(Vec::new())
    }
}

#[derive(Debug)]
struct SimDesktopState {
    platform_supported: bool,
    os_permissions_granted: bool,
    session_locked: bool,
    windows: BTreeMap<String, DesktopWindow>,
    trees: BTreeMap<String, Vec<AxNode>>,
    dispatched: Vec<DispatchedInput>,
    captures: Vec<String>,
    held_inputs: Vec<HeldInput>,
    release_calls: Vec<String>,
}

/// Deterministic local desktop simulator enforcing the same protected-surface
/// double-check as the native helper.
#[derive(Debug)]
pub struct SimulatedDesktopCuaExecutor {
    state: Mutex<SimDesktopState>,
}

impl Default for SimulatedDesktopCuaExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedDesktopCuaExecutor {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SimDesktopState {
                platform_supported: true,
                os_permissions_granted: true,
                session_locked: false,
                windows: BTreeMap::new(),
                trees: BTreeMap::new(),
                dispatched: Vec::new(),
                captures: Vec::new(),
                held_inputs: Vec::new(),
                release_calls: Vec::new(),
            }),
        }
    }

    pub fn add_window(&self, window: DesktopWindow, tree: Vec<AxNode>) {
        let mut s = self.state.lock().expect("desktop sim lock");
        let id = window.id.clone();
        s.windows.insert(id.clone(), window);
        s.trees.insert(id, tree);
    }

    pub fn set_session_locked(&self, locked: bool) {
        self.state.lock().expect("desktop sim lock").session_locked = locked;
    }

    pub fn set_focused_secure_field(&self, window_id: &str, focused: bool) {
        let mut s = self.state.lock().expect("desktop sim lock");
        if let Some(w) = s.windows.get_mut(window_id) {
            w.focused_secure_field = focused;
        }
    }

    pub fn set_platform_supported(&self, supported: bool) {
        self.state
            .lock()
            .expect("desktop sim lock")
            .platform_supported = supported;
    }

    pub fn set_os_permissions_granted(&self, granted: bool) {
        self.state
            .lock()
            .expect("desktop sim lock")
            .os_permissions_granted = granted;
    }

    pub fn dispatched_for(&self, window_id: &str) -> Vec<DispatchedInput> {
        self.state
            .lock()
            .expect("desktop sim lock")
            .dispatched
            .iter()
            .filter(|d| d.window_id == window_id)
            .cloned()
            .collect()
    }

    pub fn captures_for(&self, window_id: &str) -> usize {
        self.state
            .lock()
            .expect("desktop sim lock")
            .captures
            .iter()
            .filter(|id| id.as_str() == window_id)
            .count()
    }

    pub fn release_calls(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("desktop sim lock")
            .release_calls
            .clone()
    }

    pub fn held_inputs(&self) -> Vec<HeldInput> {
        self.state
            .lock()
            .expect("desktop sim lock")
            .held_inputs
            .clone()
    }
}

impl DesktopCuaExecutor for SimulatedDesktopCuaExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::Simulated
    }

    fn platform_supported(&self) -> bool {
        self.state
            .lock()
            .expect("desktop sim lock")
            .platform_supported
    }

    fn os_permissions_granted(&self) -> bool {
        self.state
            .lock()
            .expect("desktop sim lock")
            .os_permissions_granted
    }

    fn session_locked(&self) -> bool {
        self.state.lock().expect("desktop sim lock").session_locked
    }

    fn window(&self, window_id: &str) -> Option<DesktopWindow> {
        self.state
            .lock()
            .expect("desktop sim lock")
            .windows
            .get(window_id)
            .cloned()
    }

    fn all_windows(&self) -> Vec<DesktopWindow> {
        self.state
            .lock()
            .expect("desktop sim lock")
            .windows
            .values()
            .cloned()
            .collect()
    }

    fn observe_tree(
        &self,
        _lease_id: &str,
        window_id: &str,
        extra_protected: &[String],
    ) -> Result<Vec<AxNode>, AdapterError> {
        let s = self.state.lock().expect("desktop sim lock");
        if !s.platform_supported {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !s.os_permissions_granted {
            return Err(AdapterError::OsPermissionMissing);
        }
        let window = s
            .windows
            .get(window_id)
            .ok_or(AdapterError::WindowNotFound)?;
        evaluate_surface(
            s.session_locked,
            window,
            LeaseMatch::Active,
            SurfaceOp::ObserveTree,
            extra_protected,
        )
        .map_err(AdapterError::PolicyDenied)?;
        let nodes = s.trees.get(window_id).cloned().unwrap_or_default();
        Ok(redact_tree(&nodes))
    }

    fn capture_window(
        &self,
        _lease_id: &str,
        window_id: &str,
        max_long_edge: u32,
        extra_protected: &[String],
    ) -> Result<WindowCapture, AdapterError> {
        let mut s = self.state.lock().expect("desktop sim lock");
        if !s.platform_supported {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !s.os_permissions_granted {
            return Err(AdapterError::OsPermissionMissing);
        }
        let window = s
            .windows
            .get(window_id)
            .cloned()
            .ok_or(AdapterError::WindowNotFound)?;
        evaluate_surface(
            s.session_locked,
            &window,
            LeaseMatch::Active,
            SurfaceOp::Capture,
            extra_protected,
        )
        .map_err(AdapterError::PolicyDenied)?;
        let nodes = s.trees.get(window_id).cloned().unwrap_or_default();
        let blacked_out_rects = secure_field_bounds(&nodes);
        s.captures.push(window_id.to_owned());
        let clamped_w = max_long_edge.clamp(320, 1568);
        let clamped_h = (clamped_w * 9) / 16;
        Ok(WindowCapture {
            window_id: window_id.to_owned(),
            width: clamped_w,
            height: clamped_h,
            blacked_out_rects,
            mode: ExecutionMode::Simulated,
        })
    }

    fn dispatch_input(
        &self,
        lease_id: &str,
        window_id: &str,
        action: InputAction,
        extra_protected: &[String],
    ) -> Result<(), AdapterError> {
        let mut s = self.state.lock().expect("desktop sim lock");
        if !s.platform_supported {
            return Err(AdapterError::UnsupportedPlatform);
        }
        if !s.os_permissions_granted {
            return Err(AdapterError::OsPermissionMissing);
        }
        let window = s
            .windows
            .get(window_id)
            .cloned()
            .ok_or(AdapterError::WindowNotFound)?;
        evaluate_surface(
            s.session_locked,
            &window,
            LeaseMatch::Active,
            SurfaceOp::Input,
            extra_protected,
        )
        .map_err(AdapterError::PolicyDenied)?;

        match &action {
            InputAction::MouseDown { button } => {
                s.held_inputs.push(HeldInput {
                    lease_id: lease_id.to_owned(),
                    window_id: window_id.to_owned(),
                    kind: "mouse".to_owned(),
                    name: button.clone(),
                });
            }
            InputAction::MouseUp { button } => {
                s.held_inputs.retain(|h| {
                    !(h.lease_id == lease_id && h.kind == "mouse" && h.name == *button)
                });
            }
            _ => {}
        }

        s.dispatched.push(DispatchedInput {
            lease_id: lease_id.to_owned(),
            window_id: window_id.to_owned(),
            action,
        });
        Ok(())
    }

    fn release_held_inputs(&self, lease_id: &str) -> Result<Vec<HeldInput>, AdapterError> {
        let mut s = self.state.lock().expect("desktop sim lock");
        s.release_calls.push(lease_id.to_owned());
        let mut released = Vec::new();
        let mut remaining = Vec::new();
        for item in s.held_inputs.drain(..) {
            if item.lease_id == lease_id {
                released.push(item);
            } else {
                remaining.push(item);
            }
        }
        s.held_inputs = remaining;
        Ok(released)
    }
}
