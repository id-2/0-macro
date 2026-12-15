import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { safeFetch } from '@core/util/safeFetch';

const calendarHost = SERVER_HOSTS['calendar-service'];

const json = (body: unknown) => ({
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body),
});

export type CalendarShareRole = 'free_busy' | 'view' | 'edit';
export type CalendarShareStatus = 'pending' | 'accepted' | 'revoked';

export interface CalendarShare {
  id: string;
  calendarId: string;
  calendarName: string;
  calendarColor: string | null;
  calendarTimeZone: string | null;
  ownerUserId: string;
  ownerEmail: string | null;
  recipientEmail: string;
  recipientUserId: string | null;
  role: CalendarShareRole;
  status: CalendarShareStatus;
  inviteToken: string;
  createdAt: string;
  updatedAt: string;
}

export interface PublicCalendarLink {
  id: string;
  calendarId: string;
  calendarName: string;
  calendarColor: string | null;
  calendarTimeZone: string | null;
  ownerUserId: string;
  token: string;
  enabled: boolean;
  showEventTitles: boolean;
  bookingProfileId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface CalendarShareSettings {
  calendarId: string;
  calendarName: string;
  shares: CalendarShare[];
  publicLink: PublicCalendarLink | null;
  bookingProfileId: string | null;
}

export interface SharedCalendarOccurrence {
  eventId: string;
  occurrenceKey: string;
  calendarId: string;
  startsAt: string | null;
  endsAt: string | null;
  startDate: string | null;
  endDate: string | null;
  title: string | null;
  description: string | null;
  location: string | null;
  isBusyOnly: boolean;
  canEdit: boolean;
}

export interface PublicCalendarFeed {
  calendarName: string;
  calendarColor: string | null;
  calendarTimeZone: string | null;
  showEventTitles: boolean;
  bookingProfileId: string | null;
  occurrences: SharedCalendarOccurrence[];
}

export type SharedCalendarEventTime =
  | {
      kind: 'timed';
      startsAt: string;
      endsAt: string;
      timeZone?: string | null;
    }
  | {
      kind: 'allDay';
      startDate: string;
      endDate: string;
    };

export interface CreateSharedCalendarEventInput {
  title: string;
  description?: string | null;
  location?: string | null;
  time: SharedCalendarEventTime;
}

export interface UpdateSharedCalendarEventInput {
  title?: string;
  description?: string | null;
  location?: string | null;
  time?: SharedCalendarEventTime;
}

export const calendarSharingClient = {
  getSettings: (calendarId: string) =>
    fetchWithToken<CalendarShareSettings>(
      `${calendarHost}/sharing/calendars/${encodeURIComponent(calendarId)}`
    ),

  createShare: (
    calendarId: string,
    body: { recipientEmail: string; role: CalendarShareRole }
  ) =>
    fetchWithToken<CalendarShare>(
      `${calendarHost}/sharing/calendars/${encodeURIComponent(calendarId)}/shares`,
      { method: 'POST', ...json(body) }
    ),

  updateShareRole: (shareId: string, role: CalendarShareRole) =>
    fetchWithToken<CalendarShare>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}`,
      { method: 'PATCH', ...json({ role }) }
    ),

  revokeShare: (shareId: string) =>
    fetchWithToken<null>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}`,
      { method: 'DELETE' }
    ),

  upsertPublicLink: (
    calendarId: string,
    body: {
      enabled: boolean;
      showEventTitles: boolean;
      regenerateToken?: boolean;
    }
  ) =>
    fetchWithToken<PublicCalendarLink>(
      `${calendarHost}/sharing/calendars/${encodeURIComponent(calendarId)}/public-link`,
      { method: 'PUT', ...json(body) }
    ),

  revokePublicLink: (calendarId: string) =>
    fetchWithToken<null>(
      `${calendarHost}/sharing/calendars/${encodeURIComponent(calendarId)}/public-link`,
      { method: 'DELETE' }
    ),

  listIncomingShares: () =>
    fetchWithToken<{ shares: CalendarShare[] }>(
      `${calendarHost}/sharing/incoming`
    ),

  acceptShare: (shareId: string) =>
    fetchWithToken<CalendarShare>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}/accept`,
      { method: 'POST' }
    ),

  acceptShareByToken: (token: string) =>
    fetchWithToken<CalendarShare>(
      `${calendarHost}/sharing/invites/${encodeURIComponent(token)}/accept`,
      { method: 'POST' }
    ),

  listSharedOccurrences: (shareId: string, start: string, end: string) => {
    const query = new URLSearchParams({ start, end });
    return fetchWithToken<{ occurrences: SharedCalendarOccurrence[] }>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}/occurrences?${query}`
    );
  },

  createSharedEvent: (shareId: string, body: CreateSharedCalendarEventInput) =>
    fetchWithToken<{ id: string }>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}/events`,
      { method: 'POST', ...json(body) }
    ),

  updateSharedEvent: (
    shareId: string,
    eventId: string,
    body: UpdateSharedCalendarEventInput
  ) =>
    fetchWithToken<{ id: string }>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}/events/${encodeURIComponent(eventId)}`,
      { method: 'PATCH', ...json(body) }
    ),

  deleteSharedEvent: (shareId: string, eventId: string) =>
    fetchWithToken<null>(
      `${calendarHost}/sharing/shares/${encodeURIComponent(shareId)}/events/${encodeURIComponent(eventId)}`,
      { method: 'DELETE' }
    ),

  getPublicCalendarFeed: (token: string, start: string, end: string) => {
    const query = new URLSearchParams({ start, end });
    return safeFetch<PublicCalendarFeed>(
      `${calendarHost}/public-calendar/${encodeURIComponent(token)}?${query}`
    );
  },
};
