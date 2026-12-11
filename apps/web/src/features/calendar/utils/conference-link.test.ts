import { describe, expect, it } from 'vitest';
import {
  calendarCallIsUpcoming,
  calendarCallNextCheck,
  getCalendarCall,
} from '../core/calendar-call';
import { conferenceJoinUrl } from './conference-link';

describe('conferenceJoinUrl', () => {
  it('selects the calendar account for a bare Google Meet URL', () => {
    expect(
      conferenceJoinUrl(
        'https://meet.google.com/abc-defg-hij',
        'work@rox.one'
      )
    ).toBe('https://meet.google.com/abc-defg-hij?authuser=work%40rox.one');
  });

  it('replaces browser-specific account hints and preserves other parameters', () => {
    expect(
      conferenceJoinUrl(
        'https://meet.google.com/abc-defg-hij?authuser=1&hs=122#join',
        'work+calendar@rox.one'
      )
    ).toBe(
      'https://meet.google.com/abc-defg-hij?authuser=work%2Bcalendar%40rox.one&hs=122#join'
    );
  });

  it('replaces an email hint belonging to another account', () => {
    expect(
      conferenceJoinUrl(
        'https://meet.google.com/abc-defg-hij?authuser=personal%40gmail.com',
        'work@rox.one'
      )
    ).toBe('https://meet.google.com/abc-defg-hij?authuser=work%40rox.one');
  });

  it.each([undefined, '', '   '])(
    'keeps the link when no account is known (%s)',
    (email) => {
      const url = 'https://meet.google.com/abc-defg-hij?authuser=1&hs=122';
      expect(conferenceJoinUrl(url, email)).toBe(url);
    }
  );

  it.each([
    'https://zoom.us/j/123?pwd=secret',
    'https://teams.microsoft.com/l/meetup-join/123',
    'https://rox.one/app/meeting/123',
    'https://meet.google.com.example.org/abc-defg-hij',
    'https://meet.google.com@other.example/abc-defg-hij',
    'http://meet.google.com/abc-defg-hij',
    'javascript:alert(1)',
    'invalid-url',
  ])('does not attach account information to other URLs (%s)', (url) => {
    expect(conferenceJoinUrl(url, 'work@rox.one')).toBe(url);
  });
});

describe('structured calendar calls', () => {
  it('ignores pasted URLs and unsupported conference providers', () => {
    expect(
      getCalendarCall({
        conferenceProvider: 'google_meet',
        conferenceUrl: 'https://example.com/',
      })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        conferenceProvider: 'microsoft_teams',
        conferenceUrl: 'https://teams.microsoft.com.evil.example/meeting',
      })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        conferenceProvider: 'microsoft_teams',
        conferenceUrl: 'https://teams.cloud.microsoft/meet/123',
      })?.kind
    ).toBe('microsoft_teams');
    expect(
      getCalendarCall({
        conferenceProvider: 'google_meet',
        conferenceUrl: 'https://meet.google.com/abc-defg-hij',
        description: 'Related: https://rox.one/meet/abcdefghijklmnop',
      })
    ).toEqual({
      kind: 'google_meet',
      url: 'https://meet.google.com/abc-defg-hij',
    });
    expect(
      getCalendarCall({ location: 'https://rox.one/meet/abcdefghijklmnop' })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        location: 'https://zoom.us/j/123',
        description: 'https://meet.google.com/abc-defg-hij',
      })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        conferenceProvider: 'other',
        conferenceUrl: 'https://zoom.us/j/123',
      })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        conferenceProvider: 'google_meet',
        conferenceUrl: 'javascript:alert(1)',
      })
    ).toBeUndefined();
    expect(
      getCalendarCall({
        conferenceProvider: 'google_meet',
        conferenceUrl: 'https://meet.google.com/abc-defg-hij',
      })
    ).toEqual({
      kind: 'google_meet',
      url: 'https://meet.google.com/abc-defg-hij',
    });
    expect(
      getCalendarCall({
        description:
          '<p>Join Macro call: https://rox.one/meet/abcdefghijklmnop</p>',
      })
    ).toEqual({
      kind: 'macro',
      url: 'https://rox.one/meet/abcdefghijklmnop',
    });
  });
  it('emphasizes join only from ten minutes before the start through the end', () => {
    const start = '2026-12-05T12:00:00Z';
    const end = '2026-12-05T13:00:00Z';
    expect(
      calendarCallIsUpcoming(start, end, Date.parse('2026-12-05T11:49:59Z'))
    ).toBe(false);
    expect(
      calendarCallIsUpcoming(start, end, Date.parse('2026-12-05T11:50:00Z'))
    ).toBe(true);
    expect(calendarCallIsUpcoming(start, end, Date.parse(end))).toBe(true);
    expect(
      calendarCallIsUpcoming(start, end, Date.parse('2026-12-05T13:00:01Z'))
    ).toBe(false);
  });
  it('bounds distant join updates and schedules the end transition after the start transition', () => {
    const start = '2027-02-05T12:00:00Z';
    const end = '2027-02-05T13:00:00Z';
    expect(
      calendarCallNextCheck(start, end, Date.parse('2026-12-05T12:00:00Z'))
    ).toBe(2_147_483_647);
    expect(
      calendarCallNextCheck(start, end, Date.parse('2027-02-05T11:50:00Z'))
    ).toBe(70 * 60_000 + 1);
    expect(
      calendarCallNextCheck(start, end, Date.parse(end) + 1)
    ).toBeUndefined();
  });
});
