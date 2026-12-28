use std::sync::{Arc, Mutex};

use calendar_events_core::{
    models::{
        ActorInboxes, AttendeeResponseStatus, CalendarAttendeeInput, CalendarEventDraft,
        CalendarEventPatch, CalendarProvider, EventStart, ProviderCalendarTarget,
        ViewerCapabilities,
    },
    ports::{
        CalendarMutationProvider as _, CalendarUpdateScope, ProviderInstanceUpdateOutcome,
        ProviderInviteOutcome, ProviderSeriesMutationOutcome,
    },
};
use chrono::{SubsecRound as _, TimeZone as _};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::super::{RoxCalendarProvider, carry_guest_changes};
use super::*;

const ORGANIZER: &str = "organizer@rox.one";
const GUEST: &str = "guest@example.com";
const NEW_GUEST: &str = "new@example.com";

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap()
}

fn attendee(email: &str) -> CalendarAttendee {
    CalendarAttendee {
        email: email.to_string(),
        display_name: None,
        response_status: AttendeeResponseStatus::NeedsAction,
        is_organizer: false,
        is_optional: false,
        is_self: false,
        comment: None,
    }
}

fn timed(day: u32) -> EventTime {
    let starts_at = Utc.with_ymd_and_hms(2026, 6, day, 9, 0, 0).unwrap();
    EventTime::Timed {
        starts_at,
        ends_at: starts_at + Duration::hours(1),
        time_zone: Some("Europe/Berlin".to_string()),
    }
}

/// A daily series from June 10, 11:00 in Berlin.
fn series() -> CalendarEvent {
    CalendarEvent {
        id: Uuid::now_v7(),
        owner_id: "macro|organizer@rox.one".to_string(),
        ical_uid: "meeting@rox.one".to_string(),
        calendar_id: None,
        sources: Vec::new(),
        title: "Planning".to_string(),
        description: None,
        location: None,
        status: EventStatus::Confirmed,
        visibility: Default::default(),
        transparency: Default::default(),
        event_type: Default::default(),
        color_id: None,
        time: timed(10),
        recurrence_lines: vec!["RRULE:FREQ=DAILY;COUNT=5".to_string()],
        organizer_email: Some(ORGANIZER.to_string()),
        organizer_name: Some("Organizer".to_string()),
        creator_email: Some(ORGANIZER.to_string()),
        creator_name: None,
        conference_url: None,
        conference_provider: None,
        sequence: 3,
        is_read_only: false,
        attendees: vec![attendee(ORGANIZER), attendee(GUEST)],
        reminders: Default::default(),
        guest_policy: Default::default(),
        is_snapshot: false,
        viewer_can: ViewerCapabilities::NONE,
        created_at: now(),
        updated_at: now(),
    }
}

fn exception(day: u32, status: EventStatus, guests: &[&str]) -> CalendarEventOverride {
    let time = timed(day);
    let EventTime::Timed { starts_at, .. } = &time else {
        panic!("a timed exception");
    };
    let start = EventStart::Timed(*starts_at);
    CalendarEventOverride {
        reminders: None,
        automatic_decline: None,
        sequence: None,
        source_updated_at: None,
        recurrence_id: start.occurrence_key(),
        original_time: start,
        time,
        title: None,
        description: None,
        location: None,
        status: Some(status),
        visibility: None,
        transparency: None,
        color_id: None,
        attendees: (!guests.is_empty()).then(|| guests.iter().copied().map(attendee).collect()),
    }
}

/// The document's lines, unfolded.
fn lines(mail: &RoxGuestMail) -> Vec<String> {
    mail.ics
        .replace("\r\n ", "")
        .lines()
        .map(str::to_string)
        .collect()
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|candidate| candidate == line)
}

fn names(lines: &[String], email: &str) -> bool {
    lines
        .iter()
        .any(|line| line.starts_with("ATTENDEE") && line.ends_with(&format!(":mailto:{email}")))
}

fn state(event: CalendarEvent, overrides: &[CalendarEventOverride]) -> MeetingState {
    MeetingState {
        event,
        overrides: overrides.to_vec(),
    }
}

fn sent(mail: &[RoxGuestMail]) -> Vec<(RoxGuestMailKind, Vec<&str>)> {
    mail.iter()
        .map(|mail| {
            let recipients = mail.recipients.iter().map(String::as_str).collect();
            (mail.kind, recipients)
        })
        .collect()
}

#[test]
fn a_guest_of_one_occurrence_gets_that_occurrence_and_not_the_series() {
    let occurrence = exception(12, EventStatus::Confirmed, &[GUEST, NEW_GUEST]);
    let mail = guest_mail(
        Some(&state(series(), &[])),
        Some(&state(series(), &[occurrence])),
        now(),
    );

    assert_eq!(
        sent(&mail),
        [(RoxGuestMailKind::Invitation, vec![NEW_GUEST])]
    );
    assert_eq!(
        mail[0].occurrence_date,
        NaiveDate::from_ymd_opt(2026, 6, 12)
    );
    let lines = lines(&mail[0]);
    assert!(has(&lines, "METHOD:REQUEST"));
    assert!(has(
        &lines,
        "RECURRENCE-ID;TZID=Europe/Berlin:20260612T110000"
    ));
    assert!(has(&lines, "DTSTART;TZID=Europe/Berlin:20260612T110000"));
    assert!(!lines.iter().any(|line| line.starts_with("RRULE")));
    assert!(names(&lines, NEW_GUEST));
}

#[test]
fn a_new_guest_of_a_series_gets_its_moved_and_cancelled_occurrences() {
    let mut moved = exception(12, EventStatus::Confirmed, &[]);
    moved.time = EventTime::Timed {
        starts_at: Utc.with_ymd_and_hms(2026, 6, 13, 15, 0, 0).unwrap(),
        ends_at: Utc.with_ymd_and_hms(2026, 6, 13, 16, 0, 0).unwrap(),
        time_zone: None,
    };
    let overrides = [
        exception(11, EventStatus::Cancelled, &[]),
        moved,
        exception(14, EventStatus::Confirmed, &[]),
    ];
    let mut joined = series();
    joined.attendees.push(attendee(NEW_GUEST));
    let mail = guest_mail(
        Some(&state(series(), &overrides)),
        Some(&state(joined, &overrides)),
        now(),
    );

    assert_eq!(
        sent(&mail),
        [(RoxGuestMailKind::Invitation, vec![NEW_GUEST])]
    );
    let lines = lines(&mail[0]);
    let starting = |property: &str| -> Vec<&str> {
        lines
            .iter()
            .filter(|line| line.starts_with(property))
            .map(String::as_str)
            .collect()
    };
    assert_eq!(starting("RRULE"), ["RRULE:FREQ=DAILY;COUNT=5"]);
    assert_eq!(
        starting("EXDATE"),
        ["EXDATE;TZID=Europe/Berlin:20260611T110000"]
    );
    // The moved occurrence is named the way the series starts, whatever zone
    // it moved to.
    assert_eq!(
        starting("RECURRENCE-ID"),
        ["RECURRENCE-ID;TZID=Europe/Berlin:20260612T110000"]
    );
    assert!(has(&lines, "DTSTART:20260613T150000Z"));
}

#[test]
fn a_guest_taken_off_one_occurrence_does_not_get_it_back_with_the_series() {
    let overrides = [exception(
        12,
        EventStatus::Confirmed,
        &[ORGANIZER, NEW_GUEST],
    )];
    let mut before = series();
    before.attendees.push(attendee(NEW_GUEST));
    let mut renamed = before.clone();
    renamed.title = "Planning, renamed".to_string();
    let mail = guest_mail(
        Some(&state(before, &overrides)),
        Some(&state(renamed, &overrides)),
        now(),
    );

    assert_eq!(
        sent(&mail),
        [
            (RoxGuestMailKind::Invitation, vec![NEW_GUEST]),
            (RoxGuestMailKind::Invitation, vec![GUEST]),
        ]
    );
    let exdate = "EXDATE;TZID=Europe/Berlin:20260612T110000";
    assert!(!has(&lines(&mail[0]), exdate));
    assert!(has(&lines(&mail[1]), exdate));
}

#[test]
fn guests_are_invited_to_a_series_that_starts_years_ahead() {
    let years_before = Utc.with_ymd_and_hms(2023, 1, 1, 0, 0, 0).unwrap();
    let mail = guest_mail(None, Some(&state(series(), &[])), years_before);
    assert_eq!(sent(&mail), [(RoxGuestMailKind::Invitation, vec![GUEST])]);
}

#[test]
fn guests_hear_about_a_series_with_years_between_its_meetings() {
    let mut sparse = series();
    sparse.recurrence_lines = vec!["RRULE:FREQ=YEARLY;INTERVAL=5".to_string()];
    let a_year_in = Utc.with_ymd_and_hms(2027, 6, 20, 0, 0, 0).unwrap();
    let mail = guest_mail(Some(&state(sparse, &[])), None, a_year_in);
    assert_eq!(sent(&mail), [(RoxGuestMailKind::Cancellation, vec![GUEST])]);
}

#[test]
fn a_removed_guest_is_not_shown_what_the_meeting_says_since() {
    let mut next = series();
    next.attendees = vec![attendee(NEW_GUEST)];
    next.title = "Replacement".to_string();
    next.description = Some("Without them".to_string());
    next.location = Some("Elsewhere".to_string());
    let old_title = series().title;
    let mail = guest_mail(Some(&state(series(), &[])), Some(&state(next, &[])), now());
    let removal = mail
        .iter()
        .find(|mail| mail.kind == RoxGuestMailKind::Removal)
        .unwrap();
    assert_eq!(removal.recipients, [GUEST]);
    assert_eq!(removal.title, old_title);
    for secret in ["Replacement", "Without them", "Elsewhere"] {
        assert!(!removal.ics.contains(secret), "{secret} reached {GUEST}");
    }
}

#[test]
fn a_removed_guest_is_told_so_and_a_deleted_meeting_is_cancelled() {
    let mut without = series();
    without.attendees.retain(|guest| guest.email != GUEST);
    without.attendees.push(attendee(NEW_GUEST));
    let previous = state(series(), &[]);
    let removed = guest_mail(Some(&previous), Some(&state(without, &[])), now());
    assert_eq!(
        sent(&removed),
        [
            (RoxGuestMailKind::Invitation, vec![NEW_GUEST]),
            (RoxGuestMailKind::Removal, vec![GUEST]),
        ]
    );
    let removal = lines(&removed[1]);
    assert!(has(&removal, "METHOD:CANCEL"));
    assert!(has(&removal, "STATUS:CANCELLED"));
    assert!(names(&removal, GUEST));
    assert!(!names(&removal, NEW_GUEST));

    let deleted = guest_mail(Some(&previous), None, now());
    assert_eq!(
        sent(&deleted),
        [(RoxGuestMailKind::Cancellation, vec![GUEST])]
    );
    assert!(has(&lines(&deleted[0]), "SEQUENCE:4"));
}

#[test]
fn nobody_hears_about_a_meeting_that_is_over() {
    let after = Utc.with_ymd_and_hms(2026, 6, 20, 0, 0, 0).unwrap();
    let mut renamed = series();
    renamed.title = "Planning, corrected".to_string();
    let mut once = series();
    once.recurrence_lines.clear();
    for event in [series(), once] {
        let previous = state(event, &[]);
        assert_eq!(guest_mail(Some(&previous), None, now()).len(), 1);
        assert_eq!(guest_mail(Some(&previous), None, after), []);
        assert_eq!(guest_mail(None, Some(&previous), after), []);
    }
    let previous = state(series(), &[]);
    let next = state(renamed, &[]);
    assert_eq!(guest_mail(Some(&previous), Some(&next), after), []);
    assert_eq!(guest_mail(Some(&previous), Some(&next), now()).len(), 1);
}

#[test]
fn guests_hear_that_a_running_series_ends_today() {
    let midway = Utc.with_ymd_and_hms(2026, 6, 12, 12, 0, 0).unwrap();
    let mut ended = series();
    ended.recurrence_lines = vec!["RRULE:FREQ=DAILY;COUNT=3".to_string()];
    let extra = exception(13, EventStatus::Confirmed, &[GUEST, NEW_GUEST]);
    let mail = guest_mail(
        Some(&state(series(), &[extra])),
        Some(&state(ended, &[])),
        midway,
    );
    // The guest of one dropped occurrence only hears that it is off.
    assert_eq!(
        sent(&mail),
        [
            (RoxGuestMailKind::Invitation, vec![GUEST]),
            (RoxGuestMailKind::Cancellation, vec![NEW_GUEST]),
        ]
    );
    assert!(mail[1].occurrence_date.is_some());
}

#[test]
fn an_owner_who_is_not_the_organizer_mails_nobody() {
    let mut imported = series();
    imported.is_snapshot = true;
    let mut foreign = series();
    foreign.organizer_email = Some("someone@example.com".to_string());
    for event in [imported, foreign] {
        assert_eq!(guest_mail(Some(&state(event, &[])), None, now()), []);
    }
}

#[test]
fn an_answer_or_a_private_change_mails_nobody() {
    let mut answered = series();
    answered.attendees[1].response_status = AttendeeResponseStatus::Accepted;
    answered.transparency = calendar_events_core::models::EventTransparency::Transparent;
    let own_list = exception(12, EventStatus::Confirmed, &[ORGANIZER, GUEST]);
    let mail = guest_mail(
        Some(&state(series(), &[])),
        Some(&state(answered, &[own_list])),
        now(),
    );
    assert_eq!(mail, []);
}

#[test]
fn an_occurrence_with_its_own_guests_follows_the_series_list() {
    let before = [attendee(ORGANIZER), attendee(GUEST)];
    let after = [attendee(ORGANIZER), attendee(NEW_GUEST)];
    let only_there = "once@example.com";
    let mut overrides = [
        exception(12, EventStatus::Confirmed, &[ORGANIZER, GUEST, only_there]),
        exception(13, EventStatus::Confirmed, &[]),
    ];
    carry_guest_changes(&before, &after, &mut overrides);
    let list = overrides[0].attendees.as_deref().unwrap();
    let emails: Vec<&str> = list.iter().map(|guest| guest.email.as_str()).collect();
    assert_eq!(emails, [ORGANIZER, only_there, NEW_GUEST]);
    assert_eq!(overrides[1].attendees, None);
}

#[test]
fn mail_waits_for_its_own_change_and_not_forever() {
    let mail = guest_mail(Some(&state(series(), &[])), None, now());
    let pending = PendingGuestMail::default();
    let calendar = Uuid::now_v7();
    pending.put(calendar, STORED, Some(now()), mail.clone(), now());
    assert_eq!(pending.take(calendar, STORED, None), []);
    assert_eq!(pending.take(calendar, STORED, Some(now())), mail);
    assert_eq!(pending.take(calendar, STORED, Some(now())), []);

    pending.put(calendar, STORED, None, mail.clone(), now());
    let later = now() + Duration::hours(1);
    pending.put(calendar, "rox-evt:other", None, mail, later);
    assert_eq!(pending.take(calendar, STORED, None), []);
}

#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<RoxGuestMail>>>);

impl RoxInviteEmailSender for Outbox {
    fn send(&self, _calendar_id: Uuid, _provider_event_id: &str, mail: Vec<RoxGuestMail>) {
        self.0.lock().unwrap().extend(mail);
    }
}

impl Outbox {
    /// What was sent since the last call: the kind and who it went to.
    fn take(&self) -> Vec<(RoxGuestMailKind, Vec<String>)> {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .map(|mail| (mail.kind, mail.recipients))
            .collect()
    }
}

const STORED: &str = "rox-evt:stored";

fn target(owner_id: &str) -> ProviderCalendarTarget {
    ProviderCalendarTarget {
        binding: None,
        provider: CalendarProvider::Rox,
        owner_id: owner_id.to_string(),
        email_link_id: Uuid::now_v7(),
        account_id: Uuid::now_v7(),
        calendar_id: Uuid::now_v7(),
        provider_calendar_id: "rox".to_string(),
        observed_access_role: None,
        is_read_only: false,
        range: OccurrenceRange::maintenance_horizon(Utc::now()),
    }
}

/// Stores `event` as the Rox calendar's own copy, and the inbox it belongs to.
/// Only those rows matter to the provider, so what they point at is left out.
async fn store(
    pool: &PgPool,
    target: &ProviderCalendarTarget,
    provider_event_id: &str,
    event: &CalendarEvent,
) {
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query!("SET session_replication_role = replica")
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query!(
        "INSERT INTO calendar_event_sources
            (id, event_id, source_link_id, source_kind, account_id, calendar_id,
             provider_event_id, source_sequence, source_updated_at, normalized_payload)
         VALUES ($1, $2, $3, 'rox', $4, $5, $6, 0, now(), $7)",
        Uuid::now_v7(),
        event.id,
        target.email_link_id,
        target.account_id,
        target.calendar_id,
        provider_event_id,
        serde_json::json!({"event": event, "overrides": [], "occurrences": []}),
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO email_links
            (id, rox_id, fusionauth_user_id, email_address, provider, is_primary)
         VALUES ($1, $2, 'owner', $3, 'ROX', true)",
        target.email_link_id,
        target.owner_id,
        ORGANIZER,
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!("SET session_replication_role = DEFAULT")
        .execute(&mut *conn)
        .await
        .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn guests_hear_about_every_change_to_a_stored_meeting(pool: PgPool) {
    let start = (Utc::now() + Duration::days(10)).trunc_subsecs(0);
    let mut event = series();
    event.time = EventTime::Timed {
        starts_at: start,
        ends_at: start + Duration::hours(1),
        time_zone: None,
    };
    let target = target(&event.owner_id);
    store(&pool, &target, STORED, &event).await;
    let outbox = Outbox::default();
    let provider = RoxCalendarProvider::new(pool).with_invite_sender(Arc::new(outbox.clone()));
    let second = (start + Duration::days(1)).to_rfc3339();

    let replace_guest = CalendarEventPatch {
        attendees: Some(vec![CalendarAttendeeInput {
            email: NEW_GUEST.to_string(),
            is_optional: false,
            response_status: None,
        }]),
        ..Default::default()
    };
    let store_change = |id: &str, revision| {
        provider.change_stored(CalendarProvider::Rox, target.calendar_id, id, revision);
    };
    let swapped = [
        (RoxGuestMailKind::Invitation, vec![NEW_GUEST.to_string()]),
        (RoxGuestMailKind::Removal, vec![GUEST.to_string()]),
    ];
    let updated = provider
        .update_event("", &target, STORED, &replace_guest)
        .await
        .unwrap()
        .unwrap();
    // A change that is never stored mails nobody.
    assert_eq!(outbox.take(), []);
    store_change(STORED, Some(updated.event.updated_at));
    assert_eq!(outbox.take(), swapped);

    let ProviderInstanceUpdateOutcome::Applied(updated) = provider
        .update_event_instance("", &target, STORED, &second, &replace_guest)
        .await
        .unwrap()
    else {
        panic!("the occurrence exists");
    };
    store_change(STORED, Some(updated.event.updated_at));
    assert_eq!(outbox.take(), swapped);

    let actor = ActorInboxes::sole(ORGANIZER);
    let guests = replace_guest.attendees.clone().unwrap();
    let scope = CalendarUpdateScope::ThisEvent {
        recurrence_id: second.clone(),
    };
    let ProviderInviteOutcome::Applied(updated) = provider
        .add_attendees("", &target, STORED, &actor, &guests, &scope)
        .await
        .unwrap()
    else {
        panic!("the organizer may invite");
    };
    store_change(STORED, Some(updated.event.updated_at));
    let invitation = outbox.0.lock().unwrap()[0].clone();
    assert!(invitation.ics.contains("RECURRENCE-ID:"));
    assert_eq!(outbox.take(), swapped[..1]);

    let cancelled = [(RoxGuestMailKind::Cancellation, vec![GUEST.to_string()])];
    let ProviderSeriesMutationOutcome::Applied(updated) = provider
        .delete_event_instance("", &target, STORED, &second)
        .await
        .unwrap()
    else {
        panic!("the series goes on");
    };
    store_change(STORED, Some(updated.event.updated_at));
    assert_eq!(outbox.take(), cancelled);

    let ProviderSeriesMutationOutcome::Applied(updated) = provider
        .truncate_recurring_event("", &target, STORED, &second)
        .await
        .unwrap()
    else {
        panic!("the first occurrence is left");
    };
    store_change(STORED, Some(updated.event.updated_at));
    assert_eq!(
        outbox.take(),
        [(RoxGuestMailKind::Invitation, vec![GUEST.to_string()])]
    );

    provider.delete_event("", &target, STORED).await.unwrap();
    assert_eq!(outbox.take(), []);
    store_change(STORED, None);
    assert_eq!(outbox.take(), cancelled);
    provider
        .delete_event("", &target, "rox-evt:gone")
        .await
        .unwrap();
    store_change("rox-evt:gone", None);
    assert_eq!(outbox.take(), []);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_create_sent_again_invites_nobody_twice(pool: PgPool) {
    let key = Uuid::now_v7();
    let event = series();
    let target = target(&event.owner_id);
    let stored = format!("rox-evt:{}", Uuid::new_v5(&key, event.owner_id.as_bytes()));
    store(&pool, &target, &stored, &event).await;
    let outbox = Outbox::default();
    let provider = RoxCalendarProvider::new(pool).with_invite_sender(Arc::new(outbox.clone()));
    let starts_at = Utc::now() + Duration::days(10);
    let draft = |key| CalendarEventDraft {
        idempotency_key: Some(key),
        title: "Planning".to_string(),
        description: None,
        location: None,
        time: EventTime::Timed {
            starts_at,
            ends_at: starts_at + Duration::hours(1),
            time_zone: None,
        },
        attendees: vec![CalendarAttendeeInput {
            email: GUEST.to_string(),
            is_optional: false,
            response_status: None,
        }],
        recurrence_lines: Vec::new(),
        visibility: None,
        transparency: None,
        reminders: None,
        conference: None,
        out_of_office: None,
        guest_policy: None,
    };

    let invited = [(RoxGuestMailKind::Invitation, vec![GUEST.to_string()])];
    for (key, expected) in [(key, &[][..]), (Uuid::now_v7(), &invited[..])] {
        let created = provider
            .create_event("", &target, &draft(key))
            .await
            .unwrap();
        provider.change_stored(
            CalendarProvider::Rox,
            target.calendar_id,
            &created.source.details().provider_event_id,
            Some(created.event.updated_at),
        );
        assert_eq!(outbox.take(), expected);
    }
}
