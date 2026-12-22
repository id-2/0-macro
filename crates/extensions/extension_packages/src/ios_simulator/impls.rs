use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.ios-simulator";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &[
    "toolIosSimListDevices",
    "toolIosSimAttach",
    "toolIosSimScreenshot",
    "toolIosSimAction",
];
pub const MAX_AUDIT_ENTRIES: usize = 100;
pub const MAX_TEXT_LEN: usize = 512;

/// Error returned by `rox.ios-simulator` validation, lock checks, or executor calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IosSimError {
    pub code: &'static str,
    pub message: String,
}

impl IosSimError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn executor_unavailable() -> Self {
        Self::new(
            "executor_unavailable",
            "no macOS roxd runner is attached for xcrun simctl execution",
        )
    }

    pub fn permission_denied(capability: &str) -> Self {
        Self::new(
            "permission_denied",
            format!("missing required capability: {capability}"),
        )
    }

    pub fn invalid_udid(message: impl Into<String>) -> Self {
        Self::new("invalid_udid", message)
    }

    pub fn human_takeover_active() -> Self {
        Self::new(
            "human_takeover_active",
            "agent UI actions are refused while human takeover lock is enabled",
        )
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }
}

impl fmt::Display for IosSimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl Error for IosSimError {}

/// Appearance mode for an iOS Simulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimulatorAppearance {
    Light,
    Dark,
}

/// Supported simulator orientations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SimulatorOrientation {
    Portrait,
    LandscapeLeft,
    LandscapeRight,
    UpsideDown,
}

/// UI action kinds dispatched to a simulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SimulatorActionKind {
    Tap,
    Swipe,
    Type,
    Home,
    Rotate,
    Appearance,
}

/// Actor that issued a simulator command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuditActor {
    Human,
    Agent,
}

/// Outcome recorded in the simulator UI action audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuditOutcome {
    Recorded,
    Refused,
    Unavailable,
}

/// One iOS Simulator device descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorDevice {
    pub udid: String,
    pub name: String,
    pub runtime: String,
    pub state: String,
}

/// Screenshot frame returned by an executor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorScreenshot {
    pub udid: String,
    pub mime_type: String,
    pub data_base64: String,
    pub width: u32,
    pub height: u32,
}

/// Validated simulator UI action request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorActionRequest {
    pub udid: String,
    pub kind: SimulatorActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<SimulatorOrientation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<SimulatorAppearance>,
}

/// Audit entry recorded for every simulator UI command (never stores raw typed text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulatorAuditEntry {
    pub sequence: u64,
    pub session_id: String,
    pub udid: String,
    pub actor: AuditActor,
    pub kind: SimulatorActionKind,
    pub outcome: AuditOutcome,
    pub detail: String,
}

/// Fail-closed executor contract implemented by a macOS `roxd` runner.
pub trait IosSimulatorExecutor {
    fn is_available(&self) -> bool;
    fn list_devices(&mut self, booted_only: bool) -> Result<Vec<SimulatorDevice>, IosSimError>;
    fn attach(&mut self, udid: &str) -> Result<SimulatorDevice, IosSimError>;
    fn screenshot(&mut self, udid: &str) -> Result<SimulatorScreenshot, IosSimError>;
    fn run_action(&mut self, request: &SimulatorActionRequest) -> Result<Value, IosSimError>;
}

/// Default executor used when no macOS `roxd` runner is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableIosSimulatorExecutor;

impl IosSimulatorExecutor for UnavailableIosSimulatorExecutor {
    fn is_available(&self) -> bool {
        false
    }

    fn list_devices(&mut self, _booted_only: bool) -> Result<Vec<SimulatorDevice>, IosSimError> {
        Err(IosSimError::executor_unavailable())
    }

    fn attach(&mut self, _udid: &str) -> Result<SimulatorDevice, IosSimError> {
        Err(IosSimError::executor_unavailable())
    }

    fn screenshot(&mut self, _udid: &str) -> Result<SimulatorScreenshot, IosSimError> {
        Err(IosSimError::executor_unavailable())
    }

    fn run_action(&mut self, _request: &SimulatorActionRequest) -> Result<Value, IosSimError> {
        Err(IosSimError::executor_unavailable())
    }
}

/// Validate a canonical iOS Simulator UUID UDID (`8-4-4-4-12` hex digits).
pub fn validate_simulator_udid(raw: &str) -> Result<String, IosSimError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 36 {
        return Err(IosSimError::invalid_udid(
            "simulator UDID must be a 36-character UUID",
        ));
    }
    let groups = [0..8, 9..13, 14..18, 19..23, 24..36];
    let hyphens = [8usize, 13, 18, 23];
    for pos in hyphens {
        if bytes[pos] != b'-' {
            return Err(IosSimError::invalid_udid(
                "simulator UDID must follow 8-4-4-4-12 UUID format",
            ));
        }
    }
    for range in groups {
        for &b in &bytes[range] {
            if !b.is_ascii_hexdigit() {
                return Err(IosSimError::invalid_udid(
                    "simulator UDID must contain only hexadecimal characters",
                ));
            }
        }
    }
    Ok(trimmed.to_ascii_uppercase())
}

/// Service implementing the four `rox.ios-simulator` server handlers.
pub struct IosSimulatorService<E: IosSimulatorExecutor> {
    executor: E,
    attached_udids: BTreeMap<String, String>,
    takeover_locked: BTreeSet<String>,
    audit_log: Vec<SimulatorAuditEntry>,
    next_seq: u64,
}

impl Default for IosSimulatorService<UnavailableIosSimulatorExecutor> {
    fn default() -> Self {
        Self::new(UnavailableIosSimulatorExecutor)
    }
}

impl<E: IosSimulatorExecutor> IosSimulatorService<E> {
    pub fn new(executor: E) -> Self {
        Self {
            executor,
            attached_udids: BTreeMap::new(),
            takeover_locked: BTreeSet::new(),
            audit_log: Vec::new(),
            next_seq: 0,
        }
    }

    pub fn set_human_takeover(&mut self, session_id: &str, locked: bool) {
        if locked {
            self.takeover_locked.insert(session_id.to_owned());
        } else {
            self.takeover_locked.remove(session_id);
        }
    }

    pub fn is_human_takeover_active(&self, session_id: &str) -> bool {
        self.takeover_locked.contains(session_id)
    }

    pub fn audit_log(&self) -> &[SimulatorAuditEntry] {
        &self.audit_log
    }

    fn record_audit(
        &mut self,
        session_id: &str,
        udid: &str,
        actor: AuditActor,
        kind: SimulatorActionKind,
        outcome: AuditOutcome,
        detail: impl Into<String>,
    ) {
        self.next_seq += 1;
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(SimulatorAuditEntry {
            sequence: self.next_seq,
            session_id: session_id.to_owned(),
            udid: udid.to_owned(),
            actor,
            kind,
            outcome,
            detail: detail.into(),
        });
    }

    /// Server handler `toolIosSimListDevices`.
    pub fn tool_ios_sim_list_devices(
        &mut self,
        has_sessions_read: bool,
        input: &Value,
    ) -> Result<Value, IosSimError> {
        if !has_sessions_read {
            return Err(IosSimError::permission_denied("sessions.read"));
        }
        let booted_only = input
            .get("bootedOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let devices = self.executor.list_devices(booted_only)?;
        Ok(json!({
            "runnerAvailable": true,
            "devices": devices,
        }))
    }

    /// Server handler `toolIosSimAttach`.
    pub fn tool_ios_sim_attach(
        &mut self,
        session_id: &str,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, IosSimError> {
        if !has_sessions_read {
            return Err(IosSimError::permission_denied("sessions.read"));
        }
        let raw_udid = input
            .get("udid")
            .and_then(Value::as_str)
            .ok_or_else(|| IosSimError::invalid_udid("udid is required"))?;
        let udid = validate_simulator_udid(raw_udid)?;
        if !has_process_launch {
            return Err(IosSimError::permission_denied("process.launch"));
        }
        let device = self.executor.attach(&udid)?;
        self.attached_udids
            .insert(session_id.to_owned(), udid.clone());
        Ok(json!({
            "attached": true,
            "device": device,
        }))
    }

    /// Server handler `toolIosSimScreenshot`.
    pub fn tool_ios_sim_screenshot(
        &mut self,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, IosSimError> {
        if !has_sessions_read {
            return Err(IosSimError::permission_denied("sessions.read"));
        }
        let raw_udid = input
            .get("udid")
            .and_then(Value::as_str)
            .ok_or_else(|| IosSimError::invalid_udid("udid is required"))?;
        let udid = validate_simulator_udid(raw_udid)?;
        if !has_process_launch {
            return Err(IosSimError::permission_denied("process.launch"));
        }
        let shot = self.executor.screenshot(&udid)?;
        Ok(serde_json::to_value(shot).unwrap_or_else(|_| json!({})))
    }

    /// Server handler `toolIosSimAction`.
    pub fn tool_ios_sim_action(
        &mut self,
        session_id: &str,
        actor: AuditActor,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, IosSimError> {
        if !has_sessions_read {
            return Err(IosSimError::permission_denied("sessions.read"));
        }
        let raw_udid = input
            .get("udid")
            .and_then(Value::as_str)
            .ok_or_else(|| IosSimError::invalid_udid("udid is required"))?;
        let udid = validate_simulator_udid(raw_udid)?;
        let kind = match input.get("kind").and_then(Value::as_str) {
            Some("tap") => SimulatorActionKind::Tap,
            Some("swipe") => SimulatorActionKind::Swipe,
            Some("type") => SimulatorActionKind::Type,
            Some("home") => SimulatorActionKind::Home,
            Some("rotate") => SimulatorActionKind::Rotate,
            Some("appearance") => SimulatorActionKind::Appearance,
            Some(other) => {
                return Err(IosSimError::invalid_input(format!(
                    "unsupported simulator action: {other}"
                )));
            }
            None => return Err(IosSimError::invalid_input("kind is required")),
        };

        if actor == AuditActor::Agent && self.is_human_takeover_active(session_id) {
            self.record_audit(
                session_id,
                &udid,
                actor,
                kind,
                AuditOutcome::Refused,
                "blocked by human takeover lock",
            );
            return Err(IosSimError::human_takeover_active());
        }

        let text = match input.get("text").and_then(Value::as_str) {
            Some(s) if s.len() > MAX_TEXT_LEN => {
                return Err(IosSimError::invalid_input("text exceeds 512 bytes"));
            }
            Some(s) if s.contains('\0') => {
                return Err(IosSimError::invalid_input(
                    "text must not contain NUL bytes",
                ));
            }
            Some(s) => Some(s.to_owned()),
            None => None,
        };
        let orientation = match input.get("orientation").and_then(Value::as_str) {
            None => None,
            Some("portrait") => Some(SimulatorOrientation::Portrait),
            Some("landscape-left") => Some(SimulatorOrientation::LandscapeLeft),
            Some("landscape-right") => Some(SimulatorOrientation::LandscapeRight),
            Some("upside-down") => Some(SimulatorOrientation::UpsideDown),
            Some(other) => {
                return Err(IosSimError::invalid_input(format!(
                    "invalid orientation: {other}"
                )));
            }
        };
        let appearance = match input.get("appearance").and_then(Value::as_str) {
            None => None,
            Some("light") => Some(SimulatorAppearance::Light),
            Some("dark") => Some(SimulatorAppearance::Dark),
            Some(other) => {
                return Err(IosSimError::invalid_input(format!(
                    "invalid appearance: {other}"
                )));
            }
        };

        if !has_process_launch {
            return Err(IosSimError::permission_denied("process.launch"));
        }

        let request = SimulatorActionRequest {
            udid: udid.clone(),
            kind,
            x: input
                .get("x")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok()),
            y: input
                .get("y")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok()),
            text,
            orientation,
            appearance,
        };

        match self.executor.run_action(&request) {
            Ok(value) => {
                let detail = if kind == SimulatorActionKind::Type {
                    "redacted text input".to_owned()
                } else {
                    "action executed".to_owned()
                };
                self.record_audit(
                    session_id,
                    &udid,
                    actor,
                    kind,
                    AuditOutcome::Recorded,
                    detail,
                );
                Ok(value)
            }
            Err(err) => {
                self.record_audit(
                    session_id,
                    &udid,
                    actor,
                    kind,
                    AuditOutcome::Unavailable,
                    err.code,
                );
                Err(err)
            }
        }
    }
}
