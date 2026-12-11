//! Server module for D30 `rox.connector.tencent-meeting` (v0.1.1).
//!
//! Adapted from `@deepseek-ai/dsh-tencent-meeting` (MIT, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).
//! Lists the day's meetings through `tmeet` (`provider-cli`) converted strictly to
//! the user's IANA time zone (computing the exact UTC window for the local calendar
//! day), and refuses any meeting modification (`meeting.update`) without explicit
//! permission (`allow_changes == true`) before launching any CLI process.

pub mod previous;
#[cfg(test)]
mod test;

use crate::provider_cli::{
    AuditRecord, CliBinaryStatus, CliExecError, CliExecutor, CliRunRequest, CliToolKind,
    DEFAULT_TIMEOUT_MS, ExecutionMode, is_allowed_auth_url, is_safe_arg,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PACKAGE_ID: &str = "rox.connector.tencent-meeting";
pub const VERSION_CURRENT: &str = "0.1.1";
pub const ALLOWED_AUTH_HOSTS: &[&str] = &["meeting.tencent.com"];
pub const SERVER_HANDLERS: &[&str] = &["toolRun", "cliAdapter", "onSessionClosed"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum TencentMeetingAccountState {
    Unchecked,
    NotInstalled,
    SignedOut,
    Unverified,
    Connected { user_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TencentMeetingSettings {
    pub bin_dir: Option<String>,
    pub allow_changes: bool,
    pub command_timeout_ms: u32,
    pub time_zone: String,
}

impl Default for TencentMeetingSettings {
    fn default() -> Self {
        Self {
            bin_dir: None,
            allow_changes: false,
            command_timeout_ms: DEFAULT_TIMEOUT_MS,
            time_zone: "UTC".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TencentMeetingAction {
    #[serde(rename = "meeting.list")]
    MeetingList {
        date: String,
        time_zone: Option<String>,
    },
    #[serde(rename = "meeting.update")]
    MeetingUpdate {
        id: String,
        start: String,
        subject: Option<String>,
    },
}

/// Meeting converted into the user's time zone for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedMeeting {
    pub id: String,
    pub subject: String,
    pub start_utc: String,
    pub local_date: String,
    pub local_time: String,
    pub time_zone: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeetingListResult {
    pub date: String,
    pub time_zone: String,
    pub window_start_utc: String,
    pub window_end_utc: String,
    pub meetings: Vec<LocalizedMeeting>,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeetingUpdateResult {
    pub id: String,
    pub updated: bool,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TencentMeetingResult {
    List(MeetingListResult),
    Updated(MeetingUpdateResult),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TencentMeetingError {
    pub code: String,
    pub message_key: String,
}

impl TencentMeetingError {
    fn new(code: impl Into<String>, message_key: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_key: message_key.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawMeeting {
    id: String,
    subject: String,
    start_utc: String,
}

/// Parses plain-text output of `tmeet auth status` (ported from upstream `tencent-meeting/src/account.ts`).
pub fn parse_tmeet_status(
    exit_code: i32,
    stdout: &str,
) -> Result<TencentMeetingAccountState, TencentMeetingError> {
    if exit_code != 0 {
        return Err(TencentMeetingError::new(
            "command_failed",
            "error_command_failed",
        ));
    }
    let mut logged_in = false;
    let mut refresh_expired = false;
    let mut user_name: Option<String> = None;

    for raw in stdout.lines() {
        let line = raw.trim();
        if line.starts_with("Not logged in.") || line.starts_with("Session has expired.") {
            return Ok(TencentMeetingAccountState::SignedOut);
        }
        if line == "Logged in" {
            logged_in = true;
        }
        if let Some(rest) = line.strip_prefix("RefreshToken:")
            && rest.trim().starts_with("expired")
        {
            refresh_expired = true;
        }
        if let Some(rest) = line.strip_prefix("UserName:") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                user_name = Some(trimmed.to_owned());
            }
        }
    }

    if !logged_in {
        return Err(TencentMeetingError::new(
            "unknown_status",
            "error_unverified",
        ));
    }
    if refresh_expired {
        return Ok(TencentMeetingAccountState::SignedOut);
    }
    match user_name {
        Some(name) => Ok(TencentMeetingAccountState::Connected { user_name: name }),
        None => Ok(TencentMeetingAccountState::Unverified),
    }
}

/// Extracts and allowlist-validates `authorize url: https://meeting.tencent.com/...`.
pub fn parse_tmeet_login_url(line: &str) -> Option<String> {
    let url = line.strip_prefix("authorize url: ")?.trim();
    if is_allowed_auth_url(url, ALLOWED_AUTH_HOSTS) {
        Some(url.to_owned())
    } else {
        None
    }
}

/// Returns fixed UTC offset in minutes for supported IANA zones or `±HH:MM` offsets.
pub fn utc_offset_minutes(tz: &str) -> Result<i32, TencentMeetingError> {
    match tz {
        "UTC" | "Etc/UTC" | "Europe/London" => Ok(0),
        "Europe/Berlin" | "Europe/Paris" => Ok(60),
        "Europe/Moscow" | "Europe/Istanbul" | "Asia/Riyadh" => Ok(180),
        "Asia/Dubai" => Ok(240),
        "Asia/Almaty" => Ok(300),
        "Asia/Kolkata" => Ok(330),
        "Asia/Bangkok" => Ok(420),
        "Asia/Shanghai" | "Asia/Singapore" | "Asia/Hong_Kong" => Ok(480),
        "Asia/Tokyo" | "Asia/Seoul" => Ok(540),
        "America/New_York" => Ok(-300),
        "America/Chicago" => Ok(-360),
        "America/Los_Angeles" => Ok(-480),
        other => parse_offset_string(other)
            .ok_or_else(|| TencentMeetingError::new("invalid_time_zone", "error_command_failed")),
    }
}

fn parse_offset_string(s: &str) -> Option<i32> {
    let bytes = s.as_bytes();
    if bytes.len() != 6 || (bytes[0] != b'+' && bytes[0] != b'-') || bytes[3] != b':' {
        return None;
    }
    let sign = if bytes[0] == b'+' { 1 } else { -1 };
    let hh: i32 = s[1..3].parse().ok()?;
    let mm: i32 = s[4..6].parse().ok()?;
    if hh > 14 || mm >= 60 {
        return None;
    }
    Some(sign * (hh * 60 + mm))
}

/// Civil date (`YYYY-MM-DD`) to days since Unix epoch (1970-01-01), Howard Hinnant's algorithm.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = u64::from(m);
    let d = u64::from(d);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Days since Unix epoch back to civil `(year, month, day)`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn parse_date_ymd(date: &str) -> Result<(i64, u32, u32), TencentMeetingError> {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return Err(TencentMeetingError::new(
            "invalid_date",
            "error_command_failed",
        ));
    }
    let y: i64 = parts[0]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_date", "error_command_failed"))?;
    let m: u32 = parts[1]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_date", "error_command_failed"))?;
    let d: u32 = parts[2]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_date", "error_command_failed"))?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(TencentMeetingError::new(
            "invalid_date",
            "error_command_failed",
        ));
    }
    Ok((y, m, d))
}

/// Parses an RFC 3339 UTC timestamp `YYYY-MM-DDTHH:MM:SSZ` into Unix seconds.
pub fn parse_utc_timestamp(ts: &str) -> Result<i64, TencentMeetingError> {
    let Some(core) = ts.strip_suffix('Z') else {
        return Err(TencentMeetingError::new(
            "invalid_timestamp",
            "error_command_failed",
        ));
    };
    let Some((date_part, time_part)) = core.split_once('T') else {
        return Err(TencentMeetingError::new(
            "invalid_timestamp",
            "error_command_failed",
        ));
    };
    let (y, m, d) = parse_date_ymd(date_part)?;
    let t: Vec<&str> = time_part.split(':').collect();
    if t.len() != 3 {
        return Err(TencentMeetingError::new(
            "invalid_timestamp",
            "error_command_failed",
        ));
    }
    let hh: i64 = t[0]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_timestamp", "error_command_failed"))?;
    let mm: i64 = t[1]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_timestamp", "error_command_failed"))?;
    let ss: i64 = t[2]
        .parse()
        .map_err(|_| TencentMeetingError::new("invalid_timestamp", "error_command_failed"))?;
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) || !(0..=59).contains(&ss) {
        return Err(TencentMeetingError::new(
            "invalid_timestamp",
            "error_command_failed",
        ));
    }
    let days = days_from_civil(y, m, d);
    Ok(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

pub fn format_utc_timestamp(epoch_secs: i64) -> String {
    let days = epoch_secs.div_euclid(86_400);
    let rem = epoch_secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;
    let ss = rem % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Computes the exact UTC `[start, end)` window covering local calendar day `date` in `time_zone`.
pub fn local_day_utc_window(
    date: &str,
    time_zone: &str,
) -> Result<(i64, i64, String, String), TencentMeetingError> {
    let (y, m, d) = parse_date_ymd(date)?;
    let offset_secs = i64::from(utc_offset_minutes(time_zone)?) * 60;
    let local_midnight_epoch = days_from_civil(y, m, d) * 86_400;
    let start_utc = local_midnight_epoch - offset_secs;
    let end_utc = start_utc + 86_400;
    Ok((
        start_utc,
        end_utc,
        format_utc_timestamp(start_utc),
        format_utc_timestamp(end_utc),
    ))
}

fn format_local_date_time(epoch_utc_secs: i64, offset_minutes: i32) -> (String, String) {
    let local_secs = epoch_utc_secs + i64::from(offset_minutes) * 60;
    let days = local_secs.div_euclid(86_400);
    let rem = local_secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;
    (format!("{y:04}-{m:02}-{d:02}"), format!("{hh:02}:{mm:02}"))
}

/// Host service for D30 `rox.connector.tencent-meeting`.
pub struct TencentMeetingConnectorService {
    executor: Arc<dyn CliExecutor>,
    settings: TencentMeetingSettings,
    enabled: bool,
    account: TencentMeetingAccountState,
    audit: Vec<AuditRecord>,
}

impl TencentMeetingConnectorService {
    pub fn new(executor: Arc<dyn CliExecutor>, settings: TencentMeetingSettings) -> Self {
        Self {
            executor,
            settings,
            enabled: true,
            account: TencentMeetingAccountState::Unchecked,
            audit: Vec::new(),
        }
    }

    pub fn account(&self) -> &TencentMeetingAccountState {
        &self.account
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }

    pub fn check_account(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<TencentMeetingAccountState, TencentMeetingError> {
        if !self.enabled {
            return Err(TencentMeetingError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;

        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::Tmeet,
                operation: "auth-status".to_owned(),
                argv: vec!["auth".to_owned(), "status".to_owned()],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id,
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-status", e))?;

        let state = parse_tmeet_status(res.exit_code, &res.stdout)?;
        self.account = state.clone();
        self.record_audit(operation_id, "auth.check", "ok", "checked");
        Ok(state)
    }

    pub fn sign_out(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
    ) -> Result<TencentMeetingAccountState, TencentMeetingError> {
        if !self.enabled {
            return Err(TencentMeetingError::new("deactivated", "error_revoked"));
        }
        self.ensure_binary(operation_id)?;
        let res = self
            .executor
            .run(CliRunRequest {
                tool: CliToolKind::Tmeet,
                operation: "auth-logout".to_owned(),
                argv: vec!["auth".to_owned(), "logout".to_owned()],
                timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                awaits_user: false,
                session_id: session_id.clone(),
            })
            .map_err(|e| self.map_exec_err(operation_id, "auth-logout", e))?;
        if res.exit_code != 0 {
            return Err(TencentMeetingError::new(
                "command_failed",
                "error_command_failed",
            ));
        }
        self.check_account(operation_id, session_id)
    }

    pub fn run_action(
        &mut self,
        operation_id: &str,
        session_id: Option<String>,
        action: TencentMeetingAction,
    ) -> Result<TencentMeetingResult, TencentMeetingError> {
        if !self.enabled {
            return Err(TencentMeetingError::new("deactivated", "error_revoked"));
        }

        // Modifying a meeting without explicit permission is refused BEFORE any CLI launch.
        if matches!(action, TencentMeetingAction::MeetingUpdate { .. })
            && !self.settings.allow_changes
        {
            self.record_audit(
                operation_id,
                "meeting.update",
                "policy_denied",
                "error_change_not_allowed",
            );
            return Err(TencentMeetingError::new(
                "change_not_allowed",
                "error_change_not_allowed",
            ));
        }

        self.ensure_binary(operation_id)?;
        let status = self.check_account(operation_id, session_id.clone())?;
        if !matches!(status, TencentMeetingAccountState::Connected { .. }) {
            let key = match status {
                TencentMeetingAccountState::Unverified => "error_unverified",
                _ => "error_signed_out",
            };
            self.record_audit(operation_id, "run", "denied", key);
            return Err(TencentMeetingError::new("signed_out", key));
        }

        match action {
            TencentMeetingAction::MeetingList { date, time_zone } => {
                let tz = time_zone.unwrap_or_else(|| self.settings.time_zone.clone());
                let offset_min = utc_offset_minutes(&tz)?;
                let (win_start, win_end, win_start_iso, win_end_iso) =
                    local_day_utc_window(&date, &tz)?;

                let res = self
                    .executor
                    .run(CliRunRequest {
                        tool: CliToolKind::Tmeet,
                        operation: "meeting.list".to_owned(),
                        argv: vec![
                            "meeting".to_owned(),
                            "list".to_owned(),
                            "--from".to_owned(),
                            win_start_iso.clone(),
                            "--to".to_owned(),
                            win_end_iso.clone(),
                            "--json".to_owned(),
                        ],
                        timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                        awaits_user: false,
                        session_id,
                    })
                    .map_err(|e| self.map_exec_err(operation_id, "meeting.list", e))?;

                if res.exit_code != 0 {
                    return Err(TencentMeetingError::new(
                        "command_failed",
                        "error_command_failed",
                    ));
                }

                let raw: Vec<RawMeeting> = serde_json::from_str(&res.stdout).map_err(|_| {
                    TencentMeetingError::new("invalid_output", "error_command_failed")
                })?;
                let mut meetings = Vec::new();
                for item in raw {
                    let ts = parse_utc_timestamp(&item.start_utc)?;
                    if ts >= win_start && ts < win_end {
                        let (local_date, local_time) = format_local_date_time(ts, offset_min);
                        meetings.push(LocalizedMeeting {
                            id: item.id,
                            subject: item.subject,
                            start_utc: item.start_utc,
                            local_date,
                            local_time,
                            time_zone: tz.clone(),
                        });
                    }
                }
                self.record_audit(operation_id, "meeting.list", "ok", "completed");
                Ok(TencentMeetingResult::List(MeetingListResult {
                    date,
                    time_zone: tz,
                    window_start_utc: win_start_iso,
                    window_end_utc: win_end_iso,
                    meetings,
                    mode: res.mode,
                }))
            }
            TencentMeetingAction::MeetingUpdate { id, start, subject } => {
                if !is_safe_arg(&id, 64) || !is_safe_arg(&start, 64) {
                    return Err(TencentMeetingError::new(
                        "invalid_input",
                        "error_command_failed",
                    ));
                }
                let mut argv = vec![
                    "meeting".to_owned(),
                    "update".to_owned(),
                    "--id".to_owned(),
                    id.clone(),
                    "--start".to_owned(),
                    start,
                ];
                if let Some(subj) = subject {
                    if !is_safe_arg(&subj, 200) {
                        return Err(TencentMeetingError::new(
                            "invalid_input",
                            "error_command_failed",
                        ));
                    }
                    argv.push("--subject".to_owned());
                    argv.push(subj);
                }
                let res = self
                    .executor
                    .run(CliRunRequest {
                        tool: CliToolKind::Tmeet,
                        operation: "meeting.update".to_owned(),
                        argv,
                        timeout_ms: self.settings.command_timeout_ms.min(DEFAULT_TIMEOUT_MS),
                        awaits_user: false,
                        session_id,
                    })
                    .map_err(|e| self.map_exec_err(operation_id, "meeting.update", e))?;
                if res.exit_code != 0 {
                    return Err(TencentMeetingError::new(
                        "command_failed",
                        "error_command_failed",
                    ));
                }
                self.record_audit(operation_id, "meeting.update", "ok", "updated");
                Ok(TencentMeetingResult::Updated(MeetingUpdateResult {
                    id,
                    updated: true,
                    mode: res.mode,
                }))
            }
        }
    }

    pub fn on_session_closed(&self, session_id: &str) -> usize {
        self.executor.abort_session(session_id)
    }

    pub fn disable(&mut self) -> usize {
        self.enabled = false;
        self.executor.abort_all()
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn delete_data(&mut self) {
        let _ = self.disable();
        self.account = TencentMeetingAccountState::Unchecked;
        self.settings = TencentMeetingSettings::default();
        self.audit.clear();
    }

    pub fn diagnose(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if utc_offset_minutes(&self.settings.time_zone).is_err() {
            out.push(("invalid_tz".to_owned(), "error_command_failed".to_owned()));
        }
        match self
            .executor
            .locate(CliToolKind::Tmeet, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => {}
            CliBinaryStatus::NotInstalled => {
                out.push(("cli_missing".to_owned(), "error_cli_missing".to_owned()));
            }
            CliBinaryStatus::NotExecutable => out.push((
                "cli_not_executable".to_owned(),
                "error_cli_not_executable".to_owned(),
            )),
            CliBinaryStatus::UnsupportedPlatform => {
                out.push(("platform".to_owned(), "error_platform".to_owned()));
            }
            CliBinaryStatus::NoRuntime => {
                out.push(("no_runtime".to_owned(), "error_no_runtime".to_owned()));
            }
        }
        out
    }

    fn ensure_binary(&mut self, operation_id: &str) -> Result<(), TencentMeetingError> {
        match self
            .executor
            .locate(CliToolKind::Tmeet, self.settings.bin_dir.as_deref())
        {
            CliBinaryStatus::Found { .. } => Ok(()),
            CliBinaryStatus::NotInstalled => {
                self.account = TencentMeetingAccountState::NotInstalled;
                self.record_audit(operation_id, "cli.locate", "missing", "error_cli_missing");
                Err(TencentMeetingError::new("cli_missing", "error_cli_missing"))
            }
            CliBinaryStatus::NotExecutable => Err(TencentMeetingError::new(
                "cli_not_executable",
                "error_cli_not_executable",
            )),
            CliBinaryStatus::UnsupportedPlatform => {
                Err(TencentMeetingError::new("platform", "error_platform"))
            }
            CliBinaryStatus::NoRuntime => {
                Err(TencentMeetingError::new("no_runtime", "error_no_runtime"))
            }
        }
    }

    fn map_exec_err(
        &mut self,
        operation_id: &str,
        action: &str,
        err: CliExecError,
    ) -> TencentMeetingError {
        let key = match err {
            CliExecError::CliMissing => "error_cli_missing",
            CliExecError::CliNotExecutable => "error_cli_not_executable",
            CliExecError::UnsupportedPlatform => "error_platform",
            CliExecError::NoRuntime | CliExecError::ExecutorUnavailable => "error_no_runtime",
            CliExecError::Revoked | CliExecError::PermissionDenied { .. } => "error_revoked",
            CliExecError::Timeout { .. } => "error_timeout",
            CliExecError::OutputTooLarge { .. } => "error_output_too_large",
            CliExecError::Aborted => "action_cancel",
        };
        self.record_audit(operation_id, action, "failed", key);
        TencentMeetingError::new(key, key)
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
