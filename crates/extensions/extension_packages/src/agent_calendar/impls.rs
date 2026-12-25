use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.agent-calendar";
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRecord {
    pub session_id: String,
    pub project_id: String,
    pub project_name: String,
    pub day: String,
    pub minutes: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAggregate {
    pub project_id: String,
    pub project_name: String,
    pub sessions: usize,
    pub minutes: f64,
    pub hours: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayAggregate {
    pub day: String,
    pub sessions: usize,
    pub minutes: f64,
    pub hours: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimesheetSummary {
    pub total_sessions: usize,
    pub total_minutes: f64,
    pub total_hours: f64,
    pub by_project: Vec<ProjectAggregate>,
    pub by_day: Vec<DayAggregate>,
}

pub trait AgentCalendarHost {
    fn records(&self) -> Vec<ActivityRecord>;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimesheetInput {
    days: Option<u32>,
    project_id: Option<String>,
}

fn round_hours(minutes: f64) -> f64 {
    if !minutes.is_finite() || minutes <= 0.0 {
        return 0.0;
    }
    ((minutes / 60.0) * 100.0).round() / 100.0
}

pub fn aggregate_records(
    records: &[ActivityRecord],
    project_filter: Option<&str>,
) -> TimesheetSummary {
    let filter = project_filter
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "all");
    let mut total_sessions: BTreeSet<&str> = BTreeSet::new();
    let mut total_minutes = 0.0_f64;
    let mut by_project: BTreeMap<String, (String, BTreeSet<&str>, f64)> = BTreeMap::new();
    let mut by_day: BTreeMap<String, (BTreeSet<&str>, f64)> = BTreeMap::new();

    for rec in records {
        if !rec.minutes.is_finite() || rec.minutes < 0.0 {
            continue;
        }
        if let Some(target) = filter {
            if rec.project_id != target {
                continue;
            }
        }
        total_sessions.insert(&rec.session_id);
        total_minutes += rec.minutes;

        let proj_entry = by_project
            .entry(rec.project_id.clone())
            .or_insert_with(|| (rec.project_name.clone(), BTreeSet::new(), 0.0));
        proj_entry.1.insert(&rec.session_id);
        proj_entry.2 += rec.minutes;

        let day_entry = by_day
            .entry(rec.day.clone())
            .or_insert_with(|| (BTreeSet::new(), 0.0));
        day_entry.0.insert(&rec.session_id);
        day_entry.1 += rec.minutes;
    }

    let project_rows: Vec<ProjectAggregate> = by_project
        .into_iter()
        .map(
            |(project_id, (project_name, sessions, minutes))| ProjectAggregate {
                project_id,
                project_name,
                sessions: sessions.len(),
                minutes,
                hours: round_hours(minutes),
            },
        )
        .collect();

    let day_rows: Vec<DayAggregate> = by_day
        .into_iter()
        .map(|(day, (sessions, minutes))| DayAggregate {
            day,
            sessions: sessions.len(),
            minutes,
            hours: round_hours(minutes),
        })
        .collect();

    TimesheetSummary {
        total_sessions: total_sessions.len(),
        total_minutes,
        total_hours: round_hours(total_minutes),
        by_project: project_rows,
        by_day: day_rows,
    }
}

pub struct AgentCalendar;

impl AgentCalendar {
    pub const HANDLERS: &'static [&'static str] = &["toolTimesheet"];

    pub fn call_tool<H: AgentCalendarHost>(
        host: &H,
        contribution_id: &str,
        input: &Value,
    ) -> Result<Value, PackageError> {
        if contribution_id != "timesheet" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let parsed: TimesheetInput = serde_json::from_value(input.clone())
            .map_err(|err| PackageError::new("invalid_input", err.to_string()))?;
        if let Some(days) = parsed.days {
            if !(1..=90).contains(&days) {
                return Err(PackageError::new(
                    "invalid_input",
                    "days must be between 1 and 90",
                ));
            }
        }
        let summary = aggregate_records(&host.records(), parsed.project_id.as_deref());
        Ok(json!(summary))
    }
}
