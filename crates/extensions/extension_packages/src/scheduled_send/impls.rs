use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

pub const PACKAGE_ID: &str = "rox.scheduled-send";
pub const VERSION: &str = "0.1.0";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduledStatus {
    Pending,
    Sent,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledMessage {
    pub id: String,
    pub conversation_id: String,
    pub body: String,
    pub scheduled_for_epoch_secs: i64,
    pub status: ScheduledStatus,
}

#[derive(Default)]
pub struct ScheduleStore {
    inner: Mutex<BTreeMap<String, ScheduledMessage>>,
}

impl ScheduleStore {
    pub fn enqueue(&self, item: ScheduledMessage) -> Result<(), PackageError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| PackageError::new("internal", "schedule lock poisoned"))?;
        guard.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<ScheduledMessage>, PackageError> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| PackageError::new("internal", "schedule lock poisoned"))?;
        Ok(guard.values().cloned().collect())
    }

    pub fn set_status(&self, id: &str, status: ScheduledStatus) -> Result<bool, PackageError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| PackageError::new("internal", "schedule lock poisoned"))?;
        if let Some(entry) = guard.get_mut(id) {
            entry.status = status;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn dispatch_due(&self, now_epoch_secs: i64) -> Result<Vec<String>, PackageError> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| PackageError::new("internal", "schedule lock poisoned"))?;
        let mut dispatched = Vec::new();
        for entry in guard.values_mut() {
            if entry.status == ScheduledStatus::Pending
                && entry.scheduled_for_epoch_secs <= now_epoch_secs
            {
                entry.status = ScheduledStatus::Sent;
                dispatched.push(entry.id.clone());
            }
        }
        Ok(dispatched)
    }

    pub fn clear(&self) -> usize {
        match self.inner.lock() {
            Ok(mut guard) => {
                let count = guard.len();
                guard.clear();
                count
            }
            Err(_) => 0,
        }
    }
}

pub trait ScheduledSendHost {
    fn now_epoch_secs(&self) -> i64;
    fn store(&self) -> &ScheduleStore;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleToolInput {
    action: String,
    id: Option<String>,
    conversation_id: Option<String>,
    body: Option<String>,
    scheduled_for_iso: Option<String>,
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parses `YYYY-MM-DDTHH:MM(:SS)?Z` into Unix epoch seconds without external date crates.
pub fn parse_utc_iso_secs(raw: &str) -> Result<i64, PackageError> {
    let trimmed = raw.trim();
    let without_z = trimmed
        .strip_suffix('Z')
        .ok_or_else(|| PackageError::new("invalid_input", "scheduledForIso must end with Z"))?;
    let (date_part, time_part) = without_z
        .split_once('T')
        .ok_or_else(|| PackageError::new("invalid_input", "scheduledForIso must contain T"))?;
    let date_fields: Vec<&str> = date_part.split('-').collect();
    if date_fields.len() != 3 {
        return Err(PackageError::new("invalid_input", "invalid date format"));
    }
    let year: i64 = date_fields[0]
        .parse()
        .map_err(|_| PackageError::new("invalid_input", "invalid year"))?;
    let month: u32 = date_fields[1]
        .parse()
        .map_err(|_| PackageError::new("invalid_input", "invalid month"))?;
    let day: u32 = date_fields[2]
        .parse()
        .map_err(|_| PackageError::new("invalid_input", "invalid day"))?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return Err(PackageError::new("invalid_input", "date out of range"));
    }
    let time_fields: Vec<&str> = time_part.split(':').collect();
    if time_fields.len() != 2 && time_fields.len() != 3 {
        return Err(PackageError::new("invalid_input", "invalid time format"));
    }
    let hour: i64 = time_fields[0]
        .parse()
        .map_err(|_| PackageError::new("invalid_input", "invalid hour"))?;
    let minute: i64 = time_fields[1]
        .parse()
        .map_err(|_| PackageError::new("invalid_input", "invalid minute"))?;
    let second: i64 = if time_fields.len() == 3 {
        time_fields[2]
            .parse()
            .map_err(|_| PackageError::new("invalid_input", "invalid second"))?
    } else {
        0
    };
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
        return Err(PackageError::new("invalid_input", "time out of range"));
    }
    // Howard Hinnant's civil-from-days inverse formula for proleptic Gregorian calendar.
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Ok(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

pub struct ScheduledSend;

impl ScheduledSend {
    pub const HANDLERS: &'static [&'static str] = &["dispatchDue", "toolSchedule"];

    pub fn dispatch_due<H: ScheduledSendHost>(host: &H) -> Result<Vec<String>, PackageError> {
        host.store().dispatch_due(host.now_epoch_secs())
    }

    pub fn call_tool<H: ScheduledSendHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "schedule" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let parsed: ScheduleToolInput = serde_json::from_value(input.clone())
            .map_err(|err| PackageError::new("invalid_input", err.to_string()))?;

        match parsed.action.as_str() {
            "list" => Ok(json!({ "items": host.store().list()? })),
            "schedule" => {
                let body = parsed
                    .body
                    .map(|b| b.trim().to_owned())
                    .filter(|b| !b.is_empty())
                    .ok_or_else(|| PackageError::new("invalid_input", "body is required"))?;
                let iso = parsed.scheduled_for_iso.ok_or_else(|| {
                    PackageError::new("invalid_input", "scheduledForIso is required")
                })?;
                let ts = parse_utc_iso_secs(&iso)?;
                if ts <= host.now_epoch_secs() {
                    return Err(PackageError::new(
                        "invalid_input",
                        "scheduled time must be in the future",
                    ));
                }
                let id = parsed.id.unwrap_or_else(|| {
                    format!(
                        "sched-{ts}-{}",
                        host.store().list().map(|v| v.len()).unwrap_or(0)
                    )
                });
                let item = ScheduledMessage {
                    id,
                    conversation_id: parsed
                        .conversation_id
                        .unwrap_or_else(|| "default".to_owned()),
                    body,
                    scheduled_for_epoch_secs: ts,
                    status: ScheduledStatus::Pending,
                };
                host.store().enqueue(item.clone())?;
                Ok(json!({ "item": item }))
            }
            "cancel" | "send_now" => {
                let id = parsed
                    .id
                    .ok_or_else(|| PackageError::new("invalid_input", "id is required"))?;
                let target_status = if parsed.action == "cancel" {
                    ScheduledStatus::Cancelled
                } else {
                    ScheduledStatus::Sent
                };
                let updated = host.store().set_status(&id, target_status)?;
                if !updated {
                    return Err(PackageError::new("not_found", format!("unknown id {id}")));
                }
                Ok(json!({ "id": id, "status": target_status }))
            }
            other => Err(PackageError::new(
                "invalid_input",
                format!("unsupported action {other}"),
            )),
        }
    }

    pub fn delete_data<H: ScheduledSendHost>(host: &H) -> usize {
        host.store().clear()
    }
}
