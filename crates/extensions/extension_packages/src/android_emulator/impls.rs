use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::error::Error;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.android-emulator";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &[
    "toolAndroidEmuListAvds",
    "toolAndroidEmuBoot",
    "toolAndroidEmuScreenshot",
    "toolAndroidEmuAction",
];
pub const MAX_AVD_NAME_LEN: usize = 64;
pub const MAX_TEXT_LEN: usize = 512;
pub const MAX_LOG_ENTRIES_DEFAULT: usize = 50;
pub const MAX_LOG_ENTRIES_CAP: usize = 200;

/// Error returned by `rox.android-emulator` policy, validation, or executor calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidEmuError {
    pub code: &'static str,
    pub message: String,
}

impl AndroidEmuError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn physical_device_refused(detail: impl Into<String>) -> Self {
        Self::new("physical_device_refused", detail)
    }

    pub fn invalid_avd_name(detail: impl Into<String>) -> Self {
        Self::new("invalid_avd_name", detail)
    }

    pub fn executor_unavailable() -> Self {
        Self::new(
            "executor_unavailable",
            "no roxd runner is attached for adb or emulator execution",
        )
    }

    pub fn permission_denied(capability: &str) -> Self {
        Self::new(
            "permission_denied",
            format!("missing required capability: {capability}"),
        )
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }
}

impl fmt::Display for AndroidEmuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl Error for AndroidEmuError {}

/// Supported ADB navigation and input actions on an emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmulatorActionKind {
    Back,
    Home,
    Recent,
    Tap,
    Text,
    Shutdown,
}

/// Outcome recorded in the ADB action log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AdbLogOutcome {
    Recorded,
    Refused,
    Unavailable,
}

/// One AVD descriptor returned by the runner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvdProfile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    pub state: String,
}

/// Screenshot frame returned by an emulator executor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorScreenshot {
    pub serial: String,
    pub mime_type: String,
    pub data_base64: String,
    pub width: u32,
    pub height: u32,
}

/// Validated emulator action request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorActionRequest {
    pub serial: String,
    pub kind: EmulatorActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// ADB action log entry (redacts text payloads).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbLogEntry {
    pub sequence: u64,
    pub session_id: String,
    pub target: String,
    pub command_preview: String,
    pub outcome: AdbLogOutcome,
    pub detail: String,
}

/// Fail-closed executor contract implemented by a `roxd` runner with `adb`.
pub trait AndroidEmulatorExecutor {
    fn is_available(&self) -> bool;
    fn list_avds(&mut self) -> Result<Vec<AvdProfile>, AndroidEmuError>;
    fn boot_avd(&mut self, avd_name: &str, cold_boot: bool) -> Result<AvdProfile, AndroidEmuError>;
    fn screenshot(&mut self, serial: &str) -> Result<EmulatorScreenshot, AndroidEmuError>;
    fn run_action(&mut self, request: &EmulatorActionRequest) -> Result<Value, AndroidEmuError>;
}

/// Default executor used when no `roxd` runner is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableAndroidEmulatorExecutor;

impl AndroidEmulatorExecutor for UnavailableAndroidEmulatorExecutor {
    fn is_available(&self) -> bool {
        false
    }

    fn list_avds(&mut self) -> Result<Vec<AvdProfile>, AndroidEmuError> {
        Err(AndroidEmuError::executor_unavailable())
    }

    fn boot_avd(
        &mut self,
        _avd_name: &str,
        _cold_boot: bool,
    ) -> Result<AvdProfile, AndroidEmuError> {
        Err(AndroidEmuError::executor_unavailable())
    }

    fn screenshot(&mut self, _serial: &str) -> Result<EmulatorScreenshot, AndroidEmuError> {
        Err(AndroidEmuError::executor_unavailable())
    }

    fn run_action(&mut self, _request: &EmulatorActionRequest) -> Result<Value, AndroidEmuError> {
        Err(AndroidEmuError::executor_unavailable())
    }
}

/// Strictly accept only Android emulator serials of the form `emulator-<port>`
/// (port `1024..=65535`). USB serials, TCP/IP `host:port`, and malformed strings
/// are refused with `physical_device_refused`.
pub fn validate_emulator_serial(raw: &str) -> Result<String, AndroidEmuError> {
    let trimmed = raw.trim();
    let Some(port_str) = trimmed.strip_prefix("emulator-") else {
        return Err(AndroidEmuError::physical_device_refused(
            "only emulator-* serials are permitted; physical USB and TCP devices are refused",
        ));
    };
    if port_str.is_empty() || port_str.len() > 5 || !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AndroidEmuError::physical_device_refused(
            "emulator serial port must be numeric digits only",
        ));
    }
    let port: u16 = port_str.parse().map_err(|_| {
        AndroidEmuError::physical_device_refused("emulator serial port is out of range")
    })?;
    if port < 1024 {
        return Err(AndroidEmuError::physical_device_refused(
            "emulator serial port must be between 1024 and 65535",
        ));
    }
    Ok(format!("emulator-{port}"))
}

/// Validate an AVD profile name, rejecting traversal, leading dashes, spaces,
/// and shell metacharacters.
pub fn validate_avd_name(raw: &str) -> Result<String, AndroidEmuError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_AVD_NAME_LEN {
        return Err(AndroidEmuError::invalid_avd_name(
            "AVD name must be between 1 and 64 characters",
        ));
    }
    if trimmed.contains("..") {
        return Err(AndroidEmuError::invalid_avd_name(
            "AVD name must not contain '..'",
        ));
    }
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(AndroidEmuError::invalid_avd_name("AVD name is empty"));
    };
    if !first.is_ascii_alphanumeric() {
        return Err(AndroidEmuError::invalid_avd_name(
            "AVD name must start with an ASCII letter or digit",
        ));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return Err(AndroidEmuError::invalid_avd_name(
            "AVD name contains disallowed characters",
        ));
    }
    Ok(trimmed.to_owned())
}

fn preview_adb_command(request: &EmulatorActionRequest) -> String {
    match request.kind {
        EmulatorActionKind::Back => {
            format!(
                "adb -s {} shell input keyevent KEYCODE_BACK",
                request.serial
            )
        }
        EmulatorActionKind::Home => {
            format!(
                "adb -s {} shell input keyevent KEYCODE_HOME",
                request.serial
            )
        }
        EmulatorActionKind::Recent => format!(
            "adb -s {} shell input keyevent KEYCODE_APP_SWITCH",
            request.serial
        ),
        EmulatorActionKind::Tap => format!(
            "adb -s {} shell input tap {} {}",
            request.serial,
            request.x.unwrap_or(0),
            request.y.unwrap_or(0)
        ),
        EmulatorActionKind::Text => {
            format!("adb -s {} shell input text <redacted>", request.serial)
        }
        EmulatorActionKind::Shutdown => format!("adb -s {} emu kill", request.serial),
    }
}

/// Service implementing the four `rox.android-emulator` server handlers.
pub struct AndroidEmulatorService<E: AndroidEmulatorExecutor> {
    executor: E,
    adb_log: Vec<AdbLogEntry>,
    max_log_entries: usize,
    next_seq: u64,
}

impl Default for AndroidEmulatorService<UnavailableAndroidEmulatorExecutor> {
    fn default() -> Self {
        Self::new(UnavailableAndroidEmulatorExecutor)
    }
}

impl<E: AndroidEmulatorExecutor> AndroidEmulatorService<E> {
    pub fn new(executor: E) -> Self {
        Self {
            executor,
            adb_log: Vec::new(),
            max_log_entries: MAX_LOG_ENTRIES_DEFAULT,
            next_seq: 0,
        }
    }

    pub fn set_max_log_entries(&mut self, max: usize) {
        self.max_log_entries = max.clamp(10, MAX_LOG_ENTRIES_CAP);
    }

    pub fn adb_log(&self) -> &[AdbLogEntry] {
        &self.adb_log
    }

    fn record_log(
        &mut self,
        session_id: &str,
        target: impl Into<String>,
        command_preview: impl Into<String>,
        outcome: AdbLogOutcome,
        detail: impl Into<String>,
    ) {
        self.next_seq += 1;
        while self.adb_log.len() >= self.max_log_entries {
            self.adb_log.remove(0);
        }
        self.adb_log.push(AdbLogEntry {
            sequence: self.next_seq,
            session_id: session_id.to_owned(),
            target: target.into(),
            command_preview: command_preview.into(),
            outcome,
            detail: detail.into(),
        });
    }

    /// Server handler `toolAndroidEmuListAvds`.
    pub fn tool_android_emu_list_avds(
        &mut self,
        has_sessions_read: bool,
    ) -> Result<Value, AndroidEmuError> {
        if !has_sessions_read {
            return Err(AndroidEmuError::permission_denied("sessions.read"));
        }
        let avds = self.executor.list_avds()?;
        Ok(json!({
            "runnerAvailable": true,
            "avds": avds,
        }))
    }

    /// Server handler `toolAndroidEmuBoot`.
    pub fn tool_android_emu_boot(
        &mut self,
        session_id: &str,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, AndroidEmuError> {
        if !has_sessions_read {
            return Err(AndroidEmuError::permission_denied("sessions.read"));
        }
        let avd_raw = input
            .get("avdName")
            .and_then(Value::as_str)
            .ok_or_else(|| AndroidEmuError::invalid_avd_name("avdName is required"))?;
        let avd_name = validate_avd_name(avd_raw)?;
        let cold_boot = input
            .get("coldBoot")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !has_process_launch {
            return Err(AndroidEmuError::permission_denied("process.launch"));
        }
        let preview = if cold_boot {
            format!("emulator -avd {avd_name} -no-snapshot-load")
        } else {
            format!("emulator -avd {avd_name}")
        };
        match self.executor.boot_avd(&avd_name, cold_boot) {
            Ok(profile) => {
                self.record_log(
                    session_id,
                    &avd_name,
                    preview,
                    AdbLogOutcome::Recorded,
                    "avd boot dispatched",
                );
                Ok(serde_json::to_value(profile).unwrap_or_else(|_| json!({})))
            }
            Err(err) => {
                self.record_log(
                    session_id,
                    &avd_name,
                    preview,
                    AdbLogOutcome::Unavailable,
                    err.code,
                );
                Err(err)
            }
        }
    }

    /// Server handler `toolAndroidEmuScreenshot`.
    pub fn tool_android_emu_screenshot(
        &mut self,
        session_id: &str,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, AndroidEmuError> {
        if !has_sessions_read {
            return Err(AndroidEmuError::permission_denied("sessions.read"));
        }
        let raw_serial = input
            .get("serial")
            .and_then(Value::as_str)
            .ok_or_else(|| AndroidEmuError::physical_device_refused("serial is required"))?;
        let serial = match validate_emulator_serial(raw_serial) {
            Ok(s) => s,
            Err(err) => {
                self.record_log(
                    session_id,
                    raw_serial,
                    "adb screencap (blocked)",
                    AdbLogOutcome::Refused,
                    err.code,
                );
                return Err(err);
            }
        };
        if !has_process_launch {
            return Err(AndroidEmuError::permission_denied("process.launch"));
        }
        let shot = self.executor.screenshot(&serial)?;
        Ok(serde_json::to_value(shot).unwrap_or_else(|_| json!({})))
    }

    /// Server handler `toolAndroidEmuAction`.
    pub fn tool_android_emu_action(
        &mut self,
        session_id: &str,
        has_sessions_read: bool,
        has_process_launch: bool,
        input: &Value,
    ) -> Result<Value, AndroidEmuError> {
        if !has_sessions_read {
            return Err(AndroidEmuError::permission_denied("sessions.read"));
        }
        let raw_serial = input
            .get("serial")
            .and_then(Value::as_str)
            .ok_or_else(|| AndroidEmuError::physical_device_refused("serial is required"))?;
        let serial = match validate_emulator_serial(raw_serial) {
            Ok(s) => s,
            Err(err) => {
                self.record_log(
                    session_id,
                    raw_serial,
                    "adb action (blocked)",
                    AdbLogOutcome::Refused,
                    err.code,
                );
                return Err(err);
            }
        };
        let kind = match input.get("kind").and_then(Value::as_str) {
            Some("back") => EmulatorActionKind::Back,
            Some("home") => EmulatorActionKind::Home,
            Some("recent") => EmulatorActionKind::Recent,
            Some("tap") => EmulatorActionKind::Tap,
            Some("text") => EmulatorActionKind::Text,
            Some("shutdown") => EmulatorActionKind::Shutdown,
            Some(other) => {
                return Err(AndroidEmuError::invalid_input(format!(
                    "unsupported emulator action: {other}"
                )));
            }
            None => return Err(AndroidEmuError::invalid_input("kind is required")),
        };
        let text = match input.get("text").and_then(Value::as_str) {
            Some(s) if s.len() > MAX_TEXT_LEN => {
                return Err(AndroidEmuError::invalid_input("text exceeds 512 bytes"));
            }
            Some(s) if s.contains('\0') => {
                return Err(AndroidEmuError::invalid_input(
                    "text must not contain NUL bytes",
                ));
            }
            Some(s) => Some(s.to_owned()),
            None => None,
        };
        if !has_process_launch {
            return Err(AndroidEmuError::permission_denied("process.launch"));
        }
        let request = EmulatorActionRequest {
            serial: serial.clone(),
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
        };
        let preview = preview_adb_command(&request);
        match self.executor.run_action(&request) {
            Ok(value) => {
                self.record_log(
                    session_id,
                    &serial,
                    preview,
                    AdbLogOutcome::Recorded,
                    "action dispatched",
                );
                Ok(value)
            }
            Err(err) => {
                self.record_log(
                    session_id,
                    &serial,
                    preview,
                    AdbLogOutcome::Unavailable,
                    err.code,
                );
                Err(err)
            }
        }
    }
}
