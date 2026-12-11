//! Server module for D24 `rox.computer-control` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-cua-bundle` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Rewritten around single-window user-picked leases, a strict 10-rule protected
//! surface denylist, immediate revocation with held-input release, and typed tool
//! actions (no `cua_run_code`).

pub mod adapter;
pub mod policy;
pub mod previous;
#[cfg(test)]
mod test;

use crate::computer_control::adapter::{
    AdapterError, DesktopCuaExecutor, HeldInput, InputAction, WindowCapture,
};
use crate::computer_control::policy::{
    AxNode, DesktopWindow, LeaseMatch, SurfaceOp, evaluate_surface, protected_owner_rule,
};
use crate::provider_cli::{AuditRecord, ExecutionMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.computer-control";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const SERVER_HANDLERS: &[&str] = &[
    "toolAct",
    "desktopCuaAdapter",
    "onSessionClosed",
    "onWindowPicked",
    "watchLeases",
];

/// Settings for `rox.computer-control`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerControlSettings {
    pub allow_system_input: bool,
    pub lease_minutes: u32,
    pub max_click_hold_ms: u32,
    pub extra_protected_apps: Vec<String>,
    pub screenshot_max_long_edge: u32,
}

impl Default for ComputerControlSettings {
    fn default() -> Self {
        Self {
            allow_system_input: false,
            lease_minutes: 15,
            max_click_hold_ms: 5_000,
            extra_protected_apps: Vec::new(),
            screenshot_max_long_edge: 1_568,
        }
    }
}

/// Parameters identifying the owner and lifetime of a single-window lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseGrantContext {
    pub lease_id: String,
    pub operation_id: String,
    pub profile_id: String,
    pub session_id: String,
    pub machine_id: String,
    pub now_ms: u64,
}

/// Active single-window lease bound to one machine, app identity, PID, and generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowLease {
    pub lease_id: String,
    pub operation_id: String,
    pub profile_id: String,
    pub session_id: String,
    pub machine_id: String,
    pub app_owner: String,
    pub pid: u32,
    pub process_start_ms: u64,
    pub window_id: String,
    pub generation: u64,
    pub expires_at_ms: u64,
    pub revoked: bool,
}

/// Input accepted by agent tool `ext__rox_computer_control__act`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ActRequest {
    List,
    ObserveTree {
        lease_id: String,
        window_id: String,
    },
    Capture {
        lease_id: String,
        window_id: String,
    },
    Input {
        lease_id: String,
        window_id: String,
        action: InputAction,
        #[serde(default)]
        system_input: bool,
    },
}

/// Typed result of `ext__rox_computer_control__act`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActResponse {
    WindowList {
        windows: Vec<SelectedWindowSummary>,
        mode: ExecutionMode,
    },
    Tree {
        window_id: String,
        nodes: Vec<AxNode>,
        mode: ExecutionMode,
    },
    Capture(WindowCapture),
    Dispatched {
        window_id: String,
        dispatched: bool,
        mode: ExecutionMode,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedWindowSummary {
    pub lease_id: String,
    pub window_id: String,
    pub app_owner: String,
}

/// Service-level error returned to the host/tool caller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceError {
    pub code: String,
    pub rule_id: Option<String>,
    pub message_key: String,
}

impl ServiceError {
    fn new(code: impl Into<String>, rule_id: Option<&str>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            rule_id: rule_id.map(str::to_owned),
            message_key: message_key.into(),
        }
    }
}

/// Diagnostics entry returned by `diagnose`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticProblem {
    pub code: String,
    pub message_key: String,
}

/// Queued input request held prior to dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedAction {
    pub operation_id: String,
    pub lease_id: String,
    pub window_id: String,
    pub action: InputAction,
}

/// Stateful host service for `rox.computer-control`.
pub struct ComputerControlService {
    executor: Arc<dyn DesktopCuaExecutor>,
    settings: ComputerControlSettings,
    enabled: bool,
    permission_granted: bool,
    /// Durable per-profile revocation generation; survives disable and re-enable.
    revocation_generation: u64,
    leases: BTreeMap<String, WindowLease>,
    queued: Vec<QueuedAction>,
    audit: Vec<AuditRecord>,
}

impl ComputerControlService {
    pub fn new(executor: Arc<dyn DesktopCuaExecutor>, settings: ComputerControlSettings) -> Self {
        Self {
            executor,
            settings,
            enabled: true,
            permission_granted: true,
            revocation_generation: 1,
            leases: BTreeMap::new(),
            queued: Vec::new(),
            audit: Vec::new(),
        }
    }

    pub fn settings(&self) -> &ComputerControlSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: ComputerControlSettings) {
        self.settings = settings;
    }

    pub fn set_permission_granted(&mut self, granted: bool) {
        self.permission_granted = granted;
        if !granted {
            let _ = self.revoke_all("permission_revoked");
        }
    }

    pub fn revocation_generation(&self) -> u64 {
        self.revocation_generation
    }

    pub fn active_lease_count(&self) -> usize {
        self.leases.values().filter(|l| !l.revoked).count()
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    pub fn queued_count(&self) -> usize {
        self.queued.len()
    }

    /// Enqueues a pending input request (cancelled immediately on revoke/disable/lock/expiry).
    pub fn enqueue(&mut self, item: QueuedAction) {
        self.queued.push(item);
    }

    /// Binds a user-selected window from the Rox host picker into a single-window lease.
    pub fn grant_window_lease(
        &mut self,
        ctx: LeaseGrantContext,
        window: &DesktopWindow,
    ) -> Result<WindowLease, ServiceError> {
        if let Some(rule_id) =
            protected_owner_rule(&window.owner, &self.settings.extra_protected_apps)
        {
            self.record_audit(&ctx.operation_id, "lease.grant", "denied", rule_id);
            return Err(ServiceError::new(
                "PROTECTED_SURFACE",
                Some(rule_id),
                "error_protected_surface",
            ));
        }

        let ttl_ms = u64::from(self.settings.lease_minutes.clamp(1, 60)) * 60_000;
        let lease = WindowLease {
            lease_id: ctx.lease_id.clone(),
            operation_id: ctx.operation_id.clone(),
            profile_id: ctx.profile_id,
            session_id: ctx.session_id,
            machine_id: ctx.machine_id,
            app_owner: window.owner.clone(),
            pid: window.pid,
            process_start_ms: window.process_start_ms,
            window_id: window.id.clone(),
            generation: self.revocation_generation,
            expires_at_ms: ctx.now_ms.saturating_add(ttl_ms),
            revoked: false,
        };
        self.leases.insert(ctx.lease_id, lease.clone());
        self.record_audit(&ctx.operation_id, "lease.grant", "granted", "ok");
        Ok(lease)
    }

    /// Server handler for `card.answered` when the user picks a window in the Rox picker.
    pub fn on_window_picked(
        &mut self,
        ctx: LeaseGrantContext,
        window_id: &str,
    ) -> Result<WindowLease, ServiceError> {
        let Some(window) = self.executor.window(window_id) else {
            return Err(ServiceError::new(
                "WINDOW_NOT_SELECTED",
                Some("unselected"),
                "error_window_not_selected",
            ));
        };
        self.grant_window_lease(ctx, &window)
    }

    /// Executes `ext__rox_computer_control__act` with full policy enforcement.
    pub fn act(
        &mut self,
        operation_id: &str,
        req: ActRequest,
        now_ms: u64,
    ) -> Result<ActResponse, ServiceError> {
        if !self.enabled {
            return Err(ServiceError::new(
                "DEACTIVATED",
                None,
                "error_lease_revoked",
            ));
        }
        if !self.permission_granted {
            return Err(ServiceError::new(
                "LEASE_REVOKED",
                Some("lease-revoked"),
                "error_lease_revoked",
            ));
        }
        if !self.executor.platform_supported() {
            return Err(ServiceError::new(
                "UNSUPPORTED_PLATFORM",
                None,
                "error_unsupported_platform",
            ));
        }
        if !self.executor.os_permissions_granted() {
            return Err(ServiceError::new(
                "OS_PERMISSION_MISSING",
                None,
                "error_os_permission_missing",
            ));
        }

        let session_locked = self.executor.session_locked();
        if session_locked {
            // Immediately release held inputs and drop queued work on lock.
            let _ = self.release_all_active_held_inputs("session_locked");
            self.record_audit(operation_id, "act", "denied", "SESSION_LOCKED");
            return Err(ServiceError::new(
                "SESSION_LOCKED",
                Some("session-locked"),
                "error_session_locked",
            ));
        }

        match req {
            ActRequest::List => {
                // Only windows passing steps 1..5 are returned; agent never sees other windows.
                let mut visible = Vec::new();
                for window in self.executor.all_windows() {
                    if let Some(lease) = self.find_matching_active_lease(&window, now_ms)
                        && evaluate_surface(
                            session_locked,
                            &window,
                            LeaseMatch::Active,
                            SurfaceOp::List,
                            &self.settings.extra_protected_apps,
                        )
                        .is_ok()
                    {
                        visible.push(SelectedWindowSummary {
                            lease_id: lease.lease_id.clone(),
                            window_id: window.id.clone(),
                            app_owner: window.owner.clone(),
                        });
                    }
                }
                self.record_audit(operation_id, "window.list", "allowed", "ok");
                Ok(ActResponse::WindowList {
                    windows: visible,
                    mode: self.executor.mode(),
                })
            }
            ActRequest::ObserveTree {
                lease_id,
                window_id,
            } => {
                self.check_request(
                    operation_id,
                    &lease_id,
                    &window_id,
                    SurfaceOp::ObserveTree,
                    now_ms,
                )?;
                let nodes = self
                    .executor
                    .observe_tree(&lease_id, &window_id, &self.settings.extra_protected_apps)
                    .map_err(|e| self.map_adapter_error(operation_id, "observe.tree", e))?;
                self.record_audit(operation_id, "observe.tree", "allowed", "ok");
                Ok(ActResponse::Tree {
                    window_id,
                    nodes,
                    mode: self.executor.mode(),
                })
            }
            ActRequest::Capture {
                lease_id,
                window_id,
            } => {
                self.check_request(
                    operation_id,
                    &lease_id,
                    &window_id,
                    SurfaceOp::Capture,
                    now_ms,
                )?;
                let capture = self
                    .executor
                    .capture_window(
                        &lease_id,
                        &window_id,
                        self.settings.screenshot_max_long_edge,
                        &self.settings.extra_protected_apps,
                    )
                    .map_err(|e| self.map_adapter_error(operation_id, "capture", e))?;
                self.record_audit(operation_id, "capture", "allowed", "ok");
                Ok(ActResponse::Capture(capture))
            }
            ActRequest::Input {
                lease_id,
                window_id,
                action,
                system_input,
            } => {
                if system_input && !self.settings.allow_system_input {
                    self.record_audit(operation_id, "input", "denied", "system-input-disabled");
                    return Err(ServiceError::new(
                        "SYSTEM_INPUT_DISABLED",
                        Some("system-input-disabled"),
                        "error_protected_surface",
                    ));
                }
                self.check_request(
                    operation_id,
                    &lease_id,
                    &window_id,
                    SurfaceOp::Input,
                    now_ms,
                )?;
                let kind_label = match &action {
                    InputAction::Click { .. } => "input.click",
                    InputAction::Type { .. } => "input.type",
                    InputAction::Key { .. } => "input.key",
                    InputAction::Scroll { .. } => "input.scroll",
                    InputAction::MouseDown { .. } => "input.mouse_down",
                    InputAction::MouseUp { .. } => "input.mouse_up",
                };
                self.executor
                    .dispatch_input(
                        &lease_id,
                        &window_id,
                        action,
                        &self.settings.extra_protected_apps,
                    )
                    .map_err(|e| self.map_adapter_error(operation_id, kind_label, e))?;
                // Audit records action kind and operation_id only — NEVER typed text or window title.
                self.record_audit(operation_id, kind_label, "dispatched", "ok");
                Ok(ActResponse::Dispatched {
                    window_id,
                    dispatched: true,
                    mode: self.executor.mode(),
                })
            }
        }
    }

    /// Evaluates host-side policy before dispatching to the adapter.
    fn check_request(
        &mut self,
        operation_id: &str,
        lease_id: &str,
        window_id: &str,
        op: SurfaceOp,
        now_ms: u64,
    ) -> Result<(), ServiceError> {
        let window = self.executor.window(window_id).ok_or_else(|| {
            self.record_audit(operation_id, "act", "denied", "WINDOW_NOT_SELECTED");
            ServiceError::new(
                "WINDOW_NOT_SELECTED",
                Some("unselected"),
                "error_window_not_selected",
            )
        })?;

        let lease_match = self.match_lease(lease_id, &window, now_ms);
        if let Err(denial) = evaluate_surface(
            self.executor.session_locked(),
            &window,
            lease_match,
            op,
            &self.settings.extra_protected_apps,
        ) {
            self.record_audit(operation_id, "act", "denied", denial.rule_id);
            let msg_key = match denial.code {
                "SESSION_LOCKED" => "error_session_locked",
                "PROTECTED_SURFACE" => "error_protected_surface",
                "WINDOW_NOT_SELECTED" => "error_window_not_selected",
                "LEASE_REVOKED" => "error_lease_revoked",
                "LEASE_EXPIRED" => "error_lease_expired",
                "SECURE_FIELD_FOCUSED" => "error_secure_field_focused",
                _ => "error_protected_surface",
            };
            return Err(ServiceError::new(
                denial.code,
                Some(denial.rule_id),
                msg_key,
            ));
        }
        Ok(())
    }

    fn match_lease(&self, lease_id: &str, window: &DesktopWindow, now_ms: u64) -> LeaseMatch {
        let Some(lease) = self.leases.get(lease_id) else {
            // If revocation generation bumped past 1, unknown/old handles are treated as revoked
            // only if they match nothing active; otherwise unselected.
            return if self.revocation_generation > 1 && self.leases.is_empty() {
                LeaseMatch::Revoked
            } else {
                LeaseMatch::NotSelected
            };
        };
        if lease.window_id != window.id
            || lease.app_owner != window.owner
            || lease.pid != window.pid
            || lease.process_start_ms != window.process_start_ms
        {
            return LeaseMatch::NotSelected;
        }
        if lease.revoked || lease.generation < self.revocation_generation {
            return LeaseMatch::Revoked;
        }
        if now_ms >= lease.expires_at_ms {
            return LeaseMatch::Expired;
        }
        LeaseMatch::Active
    }

    fn find_matching_active_lease(
        &self,
        window: &DesktopWindow,
        now_ms: u64,
    ) -> Option<&WindowLease> {
        self.leases.values().find(|lease| {
            !lease.revoked
                && lease.generation == self.revocation_generation
                && now_ms < lease.expires_at_ms
                && lease.window_id == window.id
                && lease.app_owner == window.owner
                && lease.pid == window.pid
                && lease.process_start_ms == window.process_start_ms
        })
    }

    /// Revokes one specific lease cleanly without touching any other lease (safe against late release of L1 touching L2).
    pub fn release_lease(&mut self, lease_id: &str, reason: &str) -> Vec<HeldInput> {
        self.queued.retain(|q| q.lease_id != lease_id);
        let Some(lease) = self.leases.get_mut(lease_id) else {
            return Vec::new();
        };
        if lease.revoked {
            return Vec::new();
        }
        lease.revoked = true;
        let released = self
            .executor
            .release_held_inputs(lease_id)
            .unwrap_or_default();
        self.record_audit(lease_id, "lease.release", "closed", reason);
        released
    }

    /// Immediately revokes every lease, bumps durable revocation generation, rejects queued requests, and releases held inputs.
    pub fn revoke_all(&mut self, reason: &str) -> Vec<HeldInput> {
        self.revocation_generation = self.revocation_generation.saturating_add(1);
        self.queued.clear();
        let lease_ids: Vec<String> = self
            .leases
            .values()
            .filter(|l| !l.revoked)
            .map(|l| l.lease_id.clone())
            .collect();
        let mut all_released = Vec::new();
        for id in lease_ids {
            if let Some(lease) = self.leases.get_mut(&id) {
                lease.revoked = true;
            }
            if let Ok(mut released) = self.executor.release_held_inputs(&id) {
                all_released.append(&mut released);
            }
        }
        self.record_audit(reason, "lease.revoke_all", "revoked", reason);
        all_released
    }

    fn release_all_active_held_inputs(&mut self, reason: &str) -> Vec<HeldInput> {
        self.queued.clear();
        let ids: Vec<String> = self
            .leases
            .values()
            .filter(|l| !l.revoked)
            .map(|l| l.lease_id.clone())
            .collect();
        let mut all = Vec::new();
        for id in ids {
            if let Ok(mut rel) = self.executor.release_held_inputs(&id) {
                all.append(&mut rel);
            }
        }
        self.record_audit(reason, "input.release", "released", reason);
        all
    }

    /// Server handler for `session.closed`: closes leases belonging to that session.
    pub fn on_session_closed(&mut self, session_id: &str) -> Vec<HeldInput> {
        let ids: Vec<String> = self
            .leases
            .values()
            .filter(|l| !l.revoked && l.session_id == session_id)
            .map(|l| l.lease_id.clone())
            .collect();
        let mut released = Vec::new();
        for id in ids {
            released.extend(self.release_lease(&id, "session_closed"));
        }
        released
    }

    /// Background task `lease-watch`: expires overdue leases and releases held inputs.
    pub fn watch_leases(&mut self, now_ms: u64) -> usize {
        let expired: Vec<String> = self
            .leases
            .values()
            .filter(|l| !l.revoked && now_ms >= l.expires_at_ms)
            .map(|l| l.lease_id.clone())
            .collect();
        let count = expired.len();
        for id in expired {
            let _ = self.release_lease(&id, "lease_expired");
        }
        count
    }

    /// Disables the package: revokes all leases, drops queued inputs, releases held inputs.
    /// Durable `revocation_generation` survives disable so old handles remain rejected after re-enable.
    pub fn disable(&mut self) -> Vec<HeldInput> {
        self.enabled = false;
        self.revoke_all("package_disabled")
    }

    /// Re-enables the package without reviving revoked leases.
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Deletes all profile-local package data (`delete-data` lifecycle cleanup).
    pub fn delete_data(&mut self) {
        let _ = self.revoke_all("delete_data");
        self.leases.clear();
        self.queued.clear();
        self.settings = ComputerControlSettings::default();
        self.audit.clear();
    }

    /// Reports current health problems for the Diagnostics page.
    pub fn diagnose(&self) -> Vec<DiagnosticProblem> {
        let mut problems = Vec::new();
        if !self.executor.platform_supported() {
            problems.push(DiagnosticProblem {
                code: "UNSUPPORTED_PLATFORM".to_owned(),
                message_key: "error_unsupported_platform".to_owned(),
            });
        }
        if !self.executor.os_permissions_granted() {
            problems.push(DiagnosticProblem {
                code: "OS_PERMISSION_MISSING".to_owned(),
                message_key: "error_os_permission_missing".to_owned(),
            });
        }
        if !self.permission_granted {
            problems.push(DiagnosticProblem {
                code: "PERMISSION_REVOKED".to_owned(),
                message_key: "error_lease_revoked".to_owned(),
            });
        }
        if self.executor.session_locked() {
            problems.push(DiagnosticProblem {
                code: "SESSION_LOCKED".to_owned(),
                message_key: "error_session_locked".to_owned(),
            });
        }
        problems
    }

    fn map_adapter_error(
        &mut self,
        operation_id: &str,
        action: &str,
        err: AdapterError,
    ) -> ServiceError {
        match err {
            AdapterError::PolicyDenied(d) => {
                self.record_audit(operation_id, action, "denied", d.rule_id);
                let key = match d.code {
                    "SESSION_LOCKED" => "error_session_locked",
                    "SECURE_FIELD_FOCUSED" => "error_secure_field_focused",
                    "WINDOW_NOT_SELECTED" => "error_window_not_selected",
                    _ => "error_protected_surface",
                };
                ServiceError::new(d.code, Some(d.rule_id), key)
            }
            AdapterError::HelperUnavailable => {
                self.record_audit(operation_id, action, "failed", "HELPER_UNAVAILABLE");
                ServiceError::new("HELPER_UNAVAILABLE", None, "error_helper_unavailable")
            }
            AdapterError::OsPermissionMissing => {
                self.record_audit(operation_id, action, "failed", "OS_PERMISSION_MISSING");
                ServiceError::new("OS_PERMISSION_MISSING", None, "error_os_permission_missing")
            }
            AdapterError::UnsupportedPlatform => {
                self.record_audit(operation_id, action, "failed", "UNSUPPORTED_PLATFORM");
                ServiceError::new("UNSUPPORTED_PLATFORM", None, "error_unsupported_platform")
            }
            AdapterError::WindowNotFound => {
                self.record_audit(operation_id, action, "denied", "WINDOW_NOT_SELECTED");
                ServiceError::new(
                    "WINDOW_NOT_SELECTED",
                    Some("unselected"),
                    "error_window_not_selected",
                )
            }
        }
    }

    fn record_audit(&mut self, operation_id: &str, action: &str, outcome: &str, detail_code: &str) {
        self.audit.push(AuditRecord {
            operation_id: operation_id.to_owned(),
            package_id: PACKAGE_ID.to_owned(),
            action: action.to_owned(),
            outcome: outcome.to_owned(),
            detail_code: detail_code.to_owned(),
        });
    }
}
