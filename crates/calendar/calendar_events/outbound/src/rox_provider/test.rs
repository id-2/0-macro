use super::*;
use chrono::TimeZone;

fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(year, month, day, hour, min, 0)
        .single()
        .expect("valid utc timestamp")
}

fn sample_range() -> OccurrenceRange {
    OccurrenceRange {
        starts_at: utc(2026, 6, 1, 0, 0),
        ends_at: utc(2026, 6, 30, 23, 59),
        start_date: NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        end_date: NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(),
    }
}

#[test]
fn materialize_single_timed_event_respects_range() {
    let event_id = Uuid::now_v7();
    let time = EventTime::Timed {
        starts_at: utc(2026, 6, 10, 14, 0),
        ends_at: utc(2026, 6, 10, 15, 0),
        time_zone: Some("UTC".to_string()),
    };
    let in_range = materialize_occurrences(event_id, &time, &[], &[], &sample_range()).unwrap();
    assert_eq!(in_range.len(), 1);
    assert_eq!(in_range[0].event_id, event_id);
    assert!(in_range[0].recurrence_id.is_none());

    let out_range = OccurrenceRange {
        starts_at: utc(2026, 7, 1, 0, 0),
        ends_at: utc(2026, 7, 31, 23, 59),
        start_date: NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
        end_date: NaiveDate::from_ymd_opt(2026, 7, 31).unwrap(),
    };
    let empty = materialize_occurrences(event_id, &time, &[], &[], &out_range).unwrap();
    assert!(empty.is_empty());
}

#[test]
fn materialize_recurring_event_applies_override_and_cancellation() {
    let event_id = Uuid::now_v7();
    let master_time = EventTime::Timed {
        starts_at: utc(2026, 6, 1, 10, 0),
        ends_at: utc(2026, 6, 1, 11, 0),
        time_zone: Some("UTC".to_string()),
    };
    let rrule = vec!["RRULE:FREQ=DAILY;COUNT=4".to_string()];

    let day2_start = EventStart::Timed(utc(2026, 6, 2, 10, 0));
    let day3_start = EventStart::Timed(utc(2026, 6, 3, 10, 0));
    let overrides = vec![
        CalendarEventOverride {
            color_id: None,
            reminders: None,
            automatic_decline: None,
            sequence: Some(1),
            source_updated_at: Some(utc(2026, 6, 1, 12, 0)),
            recurrence_id: day2_start.occurrence_key(),
            original_time: day2_start,
            time: EventTime::Timed {
                starts_at: utc(2026, 6, 2, 16, 0),
                ends_at: utc(2026, 6, 2, 17, 0),
                time_zone: Some("UTC".to_string()),
            },
            title: Some("Moved standup".to_string()),
            description: None,
            location: None,
            status: Some(EventStatus::Confirmed),
            visibility: None,
            transparency: None,
            attendees: None,
        },
        CalendarEventOverride {
            color_id: None,
            reminders: None,
            automatic_decline: None,
            sequence: Some(1),
            source_updated_at: Some(utc(2026, 6, 1, 12, 0)),
            recurrence_id: day3_start.occurrence_key(),
            original_time: day3_start.clone(),
            time: instance_time_from_master(&master_time, &day3_start),
            title: None,
            description: None,
            location: None,
            status: Some(EventStatus::Cancelled),
            visibility: None,
            transparency: None,
            attendees: None,
        },
    ];

    let occurrences =
        materialize_occurrences(event_id, &master_time, &rrule, &overrides, &sample_range())
            .unwrap();
    assert_eq!(occurrences.len(), 3);
    assert!(matches!(
        occurrences[1].time,
        EventTime::Timed { starts_at, .. } if starts_at == utc(2026, 6, 2, 16, 0)
    ));
}

#[test]
fn truncate_recurrence_lines_replaces_count_and_until() {
    let cutoff = EventStart::Timed(utc(2026, 6, 10, 10, 0));
    let truncated = truncate_recurrence_lines(
        &["RRULE:FREQ=DAILY;COUNT=30;INTERVAL=1".to_string()],
        &cutoff,
    );
    assert_eq!(
        truncated,
        vec!["RRULE:FREQ=DAILY;INTERVAL=1;UNTIL=20260610T095959Z".to_string()]
    );
}

#[test]
fn validate_rox_conference_refuses_external_providers_and_allows_none_or_removed() {
    assert!(validate_rox_conference(None).is_ok());
    assert!(validate_rox_conference(Some(ConferenceChange::Removed)).is_ok());
    assert!(validate_rox_conference(Some(ConferenceChange::GoogleMeet)).is_err());
    assert!(validate_rox_conference(Some(ConferenceChange::MicrosoftTeams)).is_err());
}

#[test]
fn prune_stale_overrides_preserves_valid_exceptions_outside_viewport_range() {
    let master_time = EventTime::Timed {
        starts_at: utc(2026, 6, 1, 10, 0),
        ends_at: utc(2026, 6, 1, 11, 0),
        time_zone: Some("UTC".to_string()),
    };
    let rrule = vec!["RRULE:FREQ=DAILY;COUNT=60".to_string()];
    // Override on day 45 — well outside `sample_range()` (June 1..June 30)
    let far_start = EventStart::Timed(utc(2026, 7, 15, 10, 0));
    let stale_start = EventStart::Timed(utc(2026, 9, 1, 10, 0));
    let far_key = far_start.occurrence_key();
    let stale_key = stale_start.occurrence_key();
    let mut overrides = vec![
        CalendarEventOverride {
            color_id: None,
            reminders: None,
            automatic_decline: None,
            sequence: Some(1),
            source_updated_at: Some(utc(2026, 6, 1, 12, 0)),
            recurrence_id: far_key.clone(),
            original_time: far_start,
            time: EventTime::Timed {
                starts_at: utc(2026, 7, 15, 14, 0),
                ends_at: utc(2026, 7, 15, 15, 0),
                time_zone: Some("UTC".to_string()),
            },
            title: Some("Moved far instance".to_string()),
            description: None,
            location: None,
            status: Some(EventStatus::Confirmed),
            visibility: None,
            transparency: None,
            attendees: None,
        },
        CalendarEventOverride {
            color_id: None,
            reminders: None,
            automatic_decline: None,
            sequence: Some(1),
            source_updated_at: Some(utc(2026, 6, 1, 12, 0)),
            recurrence_id: stale_key,
            original_time: stale_start,
            time: EventTime::Timed {
                starts_at: utc(2026, 9, 1, 10, 0),
                ends_at: utc(2026, 9, 1, 11, 0),
                time_zone: Some("UTC".to_string()),
            },
            title: None,
            description: None,
            location: None,
            status: Some(EventStatus::Cancelled),
            visibility: None,
            transparency: None,
            attendees: None,
        },
    ];

    prune_stale_overrides(&master_time, &rrule, &mut overrides, &sample_range()).unwrap();
    assert_eq!(overrides.len(), 1);
    assert_eq!(overrides[0].recurrence_id, far_key);
}
