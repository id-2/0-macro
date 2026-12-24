use super::*;
use serde_json::json;

struct FakeCalendarHost(Vec<ActivityRecord>);

impl AgentCalendarHost for FakeCalendarHost {
    fn records(&self) -> Vec<ActivityRecord> {
        self.0.clone()
    }
}

#[test]
fn agent_calendar_handles_empty_input() {
    let host = FakeCalendarHost(Vec::new());
    let val = AgentCalendar::call_tool(&host, "timesheet", &json!({})).unwrap();
    let summary: TimesheetSummary = serde_json::from_value(val).unwrap();
    assert_eq!(summary.total_sessions, 0);
    assert_eq!(summary.total_hours, 0.0);
    assert!(summary.by_day.is_empty());
    assert!(summary.by_project.is_empty());
}

#[test]
fn agent_calendar_aggregates_by_day_and_project_with_filter() {
    let host = FakeCalendarHost(vec![
        ActivityRecord {
            session_id: "s1".to_owned(),
            project_id: "p1".to_owned(),
            project_name: "Core".to_owned(),
            day: "2026-12-20".to_owned(),
            minutes: 90.0,
        },
        ActivityRecord {
            session_id: "s1".to_owned(),
            project_id: "p1".to_owned(),
            project_name: "Core".to_owned(),
            day: "2026-12-20".to_owned(),
            minutes: 30.0,
        },
        ActivityRecord {
            session_id: "s2".to_owned(),
            project_id: "p2".to_owned(),
            project_name: "Docs".to_owned(),
            day: "2026-12-21".to_owned(),
            minutes: 60.0,
        },
    ]);
    let all: TimesheetSummary = serde_json::from_value(
        AgentCalendar::call_tool(&host, "timesheet", &json!({ "days": 7 })).unwrap(),
    )
    .unwrap();
    assert_eq!(all.total_sessions, 2);
    assert_eq!(all.total_hours, 3.0);
    assert_eq!(all.by_project.len(), 2);

    let filtered: TimesheetSummary = serde_json::from_value(
        AgentCalendar::call_tool(&host, "timesheet", &json!({ "projectId": "p1" })).unwrap(),
    )
    .unwrap();
    assert_eq!(filtered.total_sessions, 1);
    assert_eq!(filtered.total_hours, 2.0);
}

#[test]
fn agent_calendar_rejects_out_of_range_days() {
    let host = FakeCalendarHost(Vec::new());
    let err = AgentCalendar::call_tool(&host, "timesheet", &json!({ "days": 120 })).unwrap_err();
    assert_eq!(err.code, "invalid_input");
}
