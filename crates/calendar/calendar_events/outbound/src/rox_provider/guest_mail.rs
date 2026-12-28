//! What the guests of a built-in Rox calendar event are mailed about it.

mod pending;
#[cfg(test)]
mod test;

use std::collections::{BTreeMap, HashSet};

use calendar_events_core::{
    ics::{
        CalendarEventExport, CalendarEventExportAccess, IcsNoticeEvent, IcsOccurrence,
        IcsParticipant, exdate_line, render_notice_ics,
    },
    models::{
        CalendarAttendee, CalendarEvent, CalendarEventOverride, EventStatus, EventTime,
        OccurrenceRange,
    },
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use super::{instance_time_from_master, materialize_occurrences};
use crate::pg::StoredSourceProjection;

pub(super) use pending::PendingGuestMail;

/// How far ahead a series is searched for a meeting that is still to come. The
/// far search runs only when the near one finds none, so only a series with
/// years between its meetings is ever expanded that far.
const AHEAD: [Duration; 2] = [Duration::days(730), Duration::days(36_500)];

/// What a [`RoxGuestMail`] tells its recipients.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoxGuestMailKind {
    /// They are invited, or the meeting they were invited to changed.
    Invitation,
    /// The meeting is off.
    Cancellation,
    /// The meeting goes on without them.
    Removal,
}

/// One iCalendar message from a `@rox.one` organizer to guests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoxGuestMail {
    /// What the message says. An invitation's document is a `METHOD:REQUEST`,
    /// any other's a `METHOD:CANCEL`.
    pub kind: RoxGuestMailKind,
    /// The organizer's address, which the mail is sent from.
    pub organizer_email: String,
    /// The organizer's display name.
    pub organizer_name: Option<String>,
    /// The guests it goes to, never empty.
    pub recipients: Vec<String>,
    /// The meeting's title.
    pub title: String,
    /// The day of the one occurrence it is about, when it isn't about the
    /// whole meeting.
    pub occurrence_date: Option<NaiveDate>,
    /// The `VCALENDAR` document.
    pub ics: String,
}

/// Best-effort outbound sender of [`RoxGuestMail`].
pub trait RoxInviteEmailSender: Send + Sync + 'static {
    /// Deliver the messages about one change to one event, in order, without
    /// holding up the caller.
    fn send(&self, calendar_id: Uuid, provider_event_id: &str, mail: Vec<RoxGuestMail>);
}

/// A meeting as it is stored before or after a change.
#[derive(Clone)]
pub(super) struct MeetingState {
    pub(super) event: CalendarEvent,
    pub(super) overrides: Vec<CalendarEventOverride>,
}

impl MeetingState {
    pub(super) fn of(projection: &StoredSourceProjection) -> Self {
        Self {
            event: projection.event.clone(),
            overrides: projection.overrides.clone(),
        }
    }

    /// The occurrence at the start `exception` replaces, as the series alone
    /// has it.
    fn plain_occurrence(&self, exception: &CalendarEventOverride) -> CalendarEvent {
        let mut event = self.event.clone();
        event.recurrence_lines.clear();
        event.time = instance_time_from_master(&self.event.time, &exception.original_time);
        event
    }

    /// The occurrence at the start `exception` replaces, or `None` when it is
    /// cancelled.
    fn occurrence(&self, exception: &CalendarEventOverride) -> Option<CalendarEvent> {
        let mut event = self.plain_occurrence(exception);
        if let Some(own) = self.own_exception(exception) {
            if own.status == Some(EventStatus::Cancelled) {
                return None;
            }
            own.apply_to(&mut event);
        }
        Some(event)
    }

    /// This state's exception for the same occurrence as `other`.
    fn own_exception(&self, other: &CalendarEventOverride) -> Option<&CalendarEventOverride> {
        self.overrides
            .iter()
            .find(|own| own.recurrence_id == other.recurrence_id)
    }

    /// Whether some of the meeting is still to come.
    fn is_ahead(&self, now: DateTime<Utc>) -> bool {
        if ends_after(&self.event.time, now) {
            return true;
        }
        if self.event.recurrence_lines.is_empty() {
            return false;
        }
        AHEAD.into_iter().any(|ahead| {
            let range = OccurrenceRange {
                starts_at: now,
                ends_at: now + ahead,
                start_date: now.date_naive(),
                end_date: (now + ahead).date_naive(),
            };
            materialize_occurrences(
                self.event.id,
                &self.event.time,
                &self.event.recurrence_lines,
                &self.overrides,
                &range,
            )
            .is_ok_and(|occurrences| !occurrences.is_empty())
        })
    }

    /// The occurrences that `email`, a guest of the series, has no part in:
    /// the cancelled ones and those whose own guest list leaves them out.
    fn occurrences_without(&self, email: &str) -> Vec<&str> {
        self.overrides
            .iter()
            .filter(|exception| {
                self.occurrence(exception)
                    .is_none_or(|occurrence| !lists(&occurrence.attendees, email))
            })
            .map(|exception| exception.recurrence_id.as_str())
            .collect()
    }

    /// The event's recurrence lines, with an `EXDATE` for each occurrence in
    /// `without`, which the series' lines don't mention.
    fn recurrence_lines(&self, without: &[&str]) -> Vec<String> {
        let mut lines = self.event.recurrence_lines.clone();
        if !lines.is_empty() {
            lines.extend(
                self.overrides
                    .iter()
                    .filter(|ov| without.contains(&ov.recurrence_id.as_str()))
                    .map(|ov| exdate_line(&ov.original_time, &self.event.time)),
            );
        }
        lines
    }

    /// The occurrences that read differently from the series, but for those in
    /// `without`.
    fn changed_occurrences(
        &self,
        without: &[&str],
    ) -> Vec<(&CalendarEventOverride, CalendarEvent)> {
        if self.event.recurrence_lines.is_empty() {
            return Vec::new();
        }
        self.overrides
            .iter()
            .filter(|exception| !without.contains(&exception.recurrence_id.as_str()))
            .filter_map(|exception| Some((exception, self.occurrence(exception)?)))
            .filter(|(exception, occurrence)| {
                reads_differently(&self.plain_occurrence(exception), occurrence)
            })
            .collect()
    }
}

/// What the guests are owed when a meeting goes from `previous` to `next`.
///
/// `previous` is `None` for a new meeting and `next` for a removed one.
/// Nobody hears about a meeting that is over, or from an owner who isn't its
/// organizer.
pub(super) fn guest_mail(
    previous: Option<&MeetingState>,
    next: Option<&MeetingState>,
    now: DateTime<Utc>,
) -> Vec<RoxGuestMail> {
    let live = |state: &&MeetingState| state.event.status != EventStatus::Cancelled;
    let previous = previous.filter(live);
    let next = next.filter(live);
    let Some(latest) = next.or(previous) else {
        return Vec::new();
    };
    let Some(organizer_email) = organizing_owner(&latest.event) else {
        return Vec::new();
    };
    let (sequence, updated_at) = match next {
        Some(next) => (next.event.sequence, next.event.updated_at),
        // Clients drop a cancellation no newer than what they hold.
        None => (latest.event.sequence.saturating_add(1), now),
    };
    let mut post = Post {
        organizer_email,
        organizer_name: latest.event.organizer_name.clone(),
        sequence,
        updated_at,
        mail: Vec::new(),
    };

    // Guests who got the series, which says what became of each occurrence,
    // and guests who lost it.
    let mut told = HashSet::new();
    let mut dropped = HashSet::new();
    if [previous, next]
        .into_iter()
        .flatten()
        .any(|state| state.is_ahead(now))
    {
        let before = previous.map_or(&[][..], |state| &state.event.attendees);
        let after = next.map_or(&[][..], |state| &state.event.attendees);
        let changed = previous.zip(next).is_some_and(|(previous, next)| {
            reads_differently(&previous.event, &next.event)
                || previous.event.recurrence_lines != next.event.recurrence_lines
        });
        let invited = guests_where(after, |email| changed || !lists(before, email));
        let removed = guests_where(before, |email| !lists(after, email));
        told.extend(invited.iter().map(|email| email.to_ascii_lowercase()));
        dropped.extend(removed.iter().map(|email| email.to_ascii_lowercase()));
        // Each guest's series leaves out the occurrences they aren't invited
        // to, or their calendar would bring those back.
        let mut by_occurrences: BTreeMap<Vec<&str>, Vec<String>> = BTreeMap::new();
        for email in invited {
            by_occurrences
                .entry(latest.occurrences_without(&email))
                .or_default()
                .push(email);
        }
        for (without, invited) in by_occurrences {
            post.series(RoxGuestMailKind::Invitation, latest, &without, invited);
        }
        // They hear of the meeting as they knew it: what it says since is only
        // for those still invited.
        if let Some(previous) = previous {
            post.series(off(next.is_some()), previous, &[], removed);
        }
    }

    let current = next.map_or(&[][..], |state| &state.overrides);
    let gone = previous
        .map_or(&[][..], |state| &state.overrides)
        .iter()
        .filter(|ov| next.is_none_or(|next| next.own_exception(ov).is_none()));
    for exception in current.iter().chain(gone) {
        let before = previous.and_then(|state| state.occurrence(exception));
        // A meeting loses an exception only together with its occurrence.
        let after = next
            .filter(|state| state.own_exception(exception).is_some())
            .and_then(|state| state.occurrence(exception));
        if ![&before, &after]
            .into_iter()
            .flatten()
            .any(|event| ends_after(&event.time, now))
        {
            continue;
        }
        let was = before.as_ref().map_or(&[][..], |event| &event.attendees);
        let is = after.as_ref().map_or(&[][..], |event| &event.attendees);
        let changed = before
            .as_ref()
            .zip(after.as_ref())
            .is_some_and(|(before, after)| reads_differently(before, after));
        let among = |set: &HashSet<String>, email: &str| set.contains(&email.to_ascii_lowercase());
        let invited = guests_where(is, |email| {
            !among(&told, email) && (changed || !lists(was, email) || among(&dropped, email))
        });
        let removed = guests_where(was, |email| {
            !lists(is, email) && !among(&told, email) && !among(&dropped, email)
        });
        let of = IcsOccurrence {
            original: exception.original_time.clone(),
            series_time: latest.event.time.clone(),
        };
        if let Some(after) = &after {
            post.occurrence(RoxGuestMailKind::Invitation, &of, after, invited);
        }
        if let Some(before) = &before {
            post.occurrence(off(after.is_some()), &of, before, removed);
        }
    }
    post.mail
}

/// Why a guest no longer has a meeting, which `goes_on` without them or not
/// at all.
fn off(goes_on: bool) -> RoxGuestMailKind {
    if goes_on {
        RoxGuestMailKind::Removal
    } else {
        RoxGuestMailKind::Cancellation
    }
}

/// The messages about one change.
struct Post {
    organizer_email: String,
    organizer_name: Option<String>,
    sequence: u32,
    updated_at: DateTime<Utc>,
    mail: Vec<RoxGuestMail>,
}

impl Post {
    /// A message about the whole meeting, but for the occurrences in `without`.
    fn series(
        &mut self,
        kind: RoxGuestMailKind,
        state: &MeetingState,
        without: &[&str],
        recipients: Vec<String>,
    ) {
        let mut event = state.event.clone();
        event.recurrence_lines = state.recurrence_lines(without);
        let mut events = vec![self.notice(kind, &event, &recipients, None)];
        if kind == RoxGuestMailKind::Invitation {
            for (exception, occurrence) in state.changed_occurrences(without) {
                let of = IcsOccurrence {
                    original: exception.original_time.clone(),
                    series_time: state.event.time.clone(),
                };
                events.push(self.notice(kind, &occurrence, &recipients, Some(of)));
            }
        }
        self.push(kind, recipients, event.title, None, &events);
    }

    /// A message about `event`, one occurrence of a series.
    fn occurrence(
        &mut self,
        kind: RoxGuestMailKind,
        of: &IcsOccurrence,
        event: &CalendarEvent,
        recipients: Vec<String>,
    ) {
        let notice = self.notice(kind, event, &recipients, Some(of.clone()));
        let day = first_day(&event.time);
        self.push(kind, recipients, event.title.clone(), Some(day), &[notice]);
    }

    fn push(
        &mut self,
        kind: RoxGuestMailKind,
        recipients: Vec<String>,
        title: String,
        occurrence_date: Option<NaiveDate>,
        events: &[IcsNoticeEvent],
    ) {
        let mut seen = HashSet::from([self.organizer_email.to_ascii_lowercase()]);
        let recipients: Vec<String> = recipients
            .into_iter()
            .filter(|email| seen.insert(email.to_ascii_lowercase()))
            .collect();
        if recipients.is_empty() {
            return;
        }
        self.mail.push(RoxGuestMail {
            kind,
            organizer_email: self.organizer_email.clone(),
            organizer_name: self.organizer_name.clone(),
            recipients,
            title,
            occurrence_date,
            ics: render_notice_ics(events, kind != RoxGuestMailKind::Invitation),
        });
    }

    /// `event` as the document has it. An invitation names everyone invited,
    /// and any other message only the people it goes to, who may no longer be
    /// among the attendees.
    fn notice(
        &self,
        kind: RoxGuestMailKind,
        event: &CalendarEvent,
        recipients: &[String],
        occurrence: Option<IcsOccurrence>,
    ) -> IcsNoticeEvent {
        let participant = |attendee: &CalendarAttendee| IcsParticipant {
            email: attendee.email.clone(),
            name: attendee.display_name.clone(),
        };
        let invitees = if kind == RoxGuestMailKind::Invitation {
            event.attendees.iter().map(participant).collect()
        } else {
            recipients
                .iter()
                .map(|email| {
                    event
                        .attendees
                        .iter()
                        .find(|attendee| attendee.email.eq_ignore_ascii_case(email))
                        .map_or_else(
                            || IcsParticipant {
                                email: email.clone(),
                                name: None,
                            },
                            participant,
                        )
                })
                .collect()
        };
        IcsNoticeEvent {
            invitees,
            occurrence,
            event: CalendarEventExport {
                access: CalendarEventExportAccess::OwnCopy,
                owner_id: event.owner_id.clone(),
                event_type: event.event_type,
                ical_uid: event.ical_uid.clone(),
                sequence: self.sequence,
                title: event.title.clone(),
                description: event.description.clone(),
                location: event.location.clone(),
                time: event.time.clone(),
                recurrence_lines: event.recurrence_lines.clone(),
                organizer_email: event.organizer_email.clone(),
                organizer_name: event.organizer_name.clone(),
                updated_at: self.updated_at,
            },
        }
    }
}

/// The organizer's address when the calendar's owner is the organizer. An
/// event imported from someone else's meeting has another organizer, and the
/// owner doesn't speak for them.
fn organizing_owner(event: &CalendarEvent) -> Option<String> {
    let organizer = event.organizer_email.as_deref()?;
    let owner = event.creator_email.as_deref()?;
    (!event.is_snapshot && organizer.eq_ignore_ascii_case(owner)).then(|| organizer.to_string())
}

/// Whether a guest sees a difference between two versions of a meeting.
fn reads_differently(one: &CalendarEvent, other: &CalendarEvent) -> bool {
    one.time != other.time
        || one.title != other.title
        || one.description != other.description
        || one.location != other.location
}

fn ends_after(time: &EventTime, now: DateTime<Utc>) -> bool {
    match time {
        EventTime::Timed { ends_at, .. } => *ends_at > now,
        EventTime::AllDay { end_date, .. } => *end_date > now.date_naive(),
    }
}

/// The day a meeting starts, in its own time zone when that is known.
fn first_day(time: &EventTime) -> NaiveDate {
    match time {
        EventTime::Timed {
            starts_at,
            time_zone,
            ..
        } => time_zone
            .as_deref()
            .and_then(|zone| zone.parse::<Tz>().ok())
            .map_or(starts_at.date_naive(), |zone| {
                starts_at.with_timezone(&zone).date_naive()
            }),
        EventTime::AllDay { start_date, .. } => *start_date,
    }
}

fn lists(attendees: &[CalendarAttendee], email: &str) -> bool {
    attendees
        .iter()
        .any(|attendee| attendee.email.eq_ignore_ascii_case(email))
}

fn guests_where(attendees: &[CalendarAttendee], wanted: impl Fn(&str) -> bool) -> Vec<String> {
    attendees
        .iter()
        .map(|attendee| attendee.email.clone())
        .filter(|email| wanted(email))
        .collect()
}
