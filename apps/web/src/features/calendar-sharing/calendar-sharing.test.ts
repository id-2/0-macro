import type {
  CalendarShare,
  SharedCalendarOccurrence,
} from '@service-email/calendar-sharing';
import { describe, expect, it } from 'vitest';
import {
  mapSharedOccurrenceToCalendarEvent,
  sharedCalendarShareIdFromSource,
  sharedCalendarSourceId,
} from './queries';
import {
  buildBookingProfileUrl,
  buildPublicCalendarUrl,
  buildShareInviteUrl,
} from './ShareCalendarDialog';

const baseShare: CalendarShare = {
  id: 'share-111',
  calendarId: 'cal-222',
  calendarName: 'Alice Primary',
  calendarColor: '#2563eb',
  calendarTimeZone: 'Europe/Moscow',
  ownerUserId: 'macro|alice@rox.one',
  ownerEmail: 'alice@rox.one',
  recipientEmail: 'bob@rox.one',
  recipientUserId: 'macro|bob@rox.one',
  role: 'view',
  status: 'accepted',
  inviteToken: 'tok-invite',
  createdAt: '2026-12-15T00:00:00Z',
  updatedAt: '2026-12-15T00:00:00Z',
};

describe('calendar-sharing helpers', () => {
  it('round-trips shared calendar source ids cleanly', () => {
    const sourceId = sharedCalendarSourceId('share-111');
    expect(sourceId).toBe('shared-calendar:share-111');
    expect(sharedCalendarShareIdFromSource(sourceId)).toBe('share-111');
    expect(sharedCalendarShareIdFromSource('team-ooo:user-1')).toBeUndefined();
  });

  it('builds public, invite, and booking URLs with proper encoding', () => {
    expect(buildPublicCalendarUrl('abc123', 'https://app.rox.one')).toBe(
      'https://app.rox.one/app/shared-calendar/abc123'
    );
    expect(buildShareInviteUrl('inv456', 'https://app.rox.one')).toBe(
      'https://app.rox.one/app/calendar/share/inv456'
    );
    expect(buildBookingProfileUrl('prof-1', 'https://app.rox.one')).toBe(
      'https://app.rox.one/app/book/prof-1'
    );
  });

  it('maps busy-only occurrences to localized Busy label and read-only mode', () => {
    const occ: SharedCalendarOccurrence = {
      eventId: 'ev-1',
      occurrenceKey: '2026-12-16T09:00:00Z',
      calendarId: 'cal-222',
      startsAt: '2026-12-16T09:00:00Z',
      endsAt: '2026-12-16T10:00:00Z',
      startDate: null,
      endDate: null,
      title: null,
      description: null,
      location: null,
      isBusyOnly: true,
      canEdit: false,
    };

    const event = mapSharedOccurrenceToCalendarEvent(
      { ...baseShare, role: 'free_busy' },
      occ
    );
    expect(event.title).toBe('Занято');
    expect(event.isReadOnly).toBe(true);
    expect(event.allDay).toBe(false);
    expect(event.sharedCalendar).toEqual({
      shareId: 'share-111',
      role: 'free_busy',
      ownerEmail: 'alice@rox.one',
      canEdit: false,
      isBusyOnly: true,
    });
  });

  it('maps editable occurrences with title, metadata, and canEdit=true', () => {
    const occ: SharedCalendarOccurrence = {
      eventId: 'ev-2',
      occurrenceKey: '2026-12-16T12:00:00Z',
      calendarId: 'cal-222',
      startsAt: '2026-12-16T12:00:00Z',
      endsAt: '2026-12-16T13:00:00Z',
      startDate: null,
      endDate: null,
      title: 'Синк по релизу',
      description: 'Обсуждаем план',
      location: 'Переговорка 2',
      isBusyOnly: false,
      canEdit: true,
    };

    const event = mapSharedOccurrenceToCalendarEvent(
      { ...baseShare, role: 'edit' },
      occ
    );
    expect(event.title).toBe('Синк по релизу');
    expect(event.description).toBe('Обсуждаем план');
    expect(event.location).toBe('Переговорка 2');
    expect(event.isReadOnly).toBe(false);
    expect(event.sharedCalendar?.canEdit).toBe(true);
  });

  it('maps all-day occurrences using startDate and endDate', () => {
    const occ: SharedCalendarOccurrence = {
      eventId: 'ev-3',
      occurrenceKey: '2026-12-17',
      calendarId: 'cal-222',
      startsAt: null,
      endsAt: null,
      startDate: '2026-12-17',
      endDate: '2026-12-18',
      title: 'Конференция',
      description: null,
      location: null,
      isBusyOnly: false,
      canEdit: false,
    };

    const event = mapSharedOccurrenceToCalendarEvent(baseShare, occ);
    expect(event.allDay).toBe(true);
    expect(event.start).toBe('2026-12-17');
    expect(event.end).toBe('2026-12-18');
  });
});
