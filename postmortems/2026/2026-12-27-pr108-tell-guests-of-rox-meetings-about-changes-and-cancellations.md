---
pr: 108
title: "fix(calendar): tell guests of Rox meetings about changes and cancellations"
date: 2026-12-27
area: "calendar"
crates:
  - "calendar_events_core"
  - "calendar_events_outbound"
  - "calendar_service"
paths:
  - "crates/calendar/calendar_events/core/src/ics.rs"
  - "crates/calendar/calendar_events/core/src/mutations.rs"
  - "crates/calendar/calendar_events/outbound/src/rox_provider.rs"
  - "crates/calendar/calendar_events/outbound/src/rox_provider/guest_mail.rs"
  - "services/calendar_service/src/main.rs"
severity: user-facing
source: written
---

# fix(calendar): tell guests of Rox meetings about changes and cancellations

## Symptom

On a built-in Rox calendar, a guest invited to one occurrence was mailed the
whole series, in a document that did not name them. Nobody was told when a
meeting was deleted, when an occurrence was moved or cancelled, when a series
changed its rule or ended early, or when they were taken off the guest list.
Later mails about a series showed occurrences that had been cancelled. A
meeting with more than 50 guests mailed none of them.

## Root cause

The provider mailed guests from three places, always with the stored series and
`METHOD:REQUEST`, before the caller had stored the change. Google and Outlook
send their own notices, so the shared mutation code has no step that tells
guests, and the built-in provider never got one of its own. The sender put
every guest in one email, which the mail provider refuses above 50, and only
logged the refusal.

## Fix

`guest_mail.rs` compares the meeting before and after a change and writes what
each guest is owed: the series with its moved and cancelled occurrences, one
occurrence, a cancellation, or a notice that they are no longer invited. The
shared `.ics` renderer writes `METHOD:CANCEL`, `RECURRENCE-ID` and `EXDATE`.
The mail waits in the provider until the mutation service reports the change
stored (`CalendarMutationProvider::change_stored`), so a failed write mails
nobody. It is sent outside the request, in batches of recipients, waiting out
rate refusals. A write that lost to a newer one, or a create sent again, mails
nobody. A guest left out of an occurrence gets the series without it, or their
calendar would bring it back. A guest taken off a meeting is mailed the details
they already had, never the ones it was saved with. A meeting that is over, or
a copy of someone else's meeting, mails nobody. A guest added to or taken off a
series is also added to or taken off the occurrences that keep a guest list of
their own.

Delivery stays best effort: mail still unsent when the service has waited its
ten seconds at shutdown is lost.

## How it was found

Reading the provider against what each mutation should send. The tests covered
only how occurrences are expanded. No earlier fix covers this; the renderer
was shared since it was written, so the new notices extend it.
