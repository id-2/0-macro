import { describe, expect, it } from 'vitest';
import {
  describeUserAgent,
  formatSecurityDate,
  sessionDescription,
  sessionTitle,
} from './session-display';
import type { ActiveSessionItem } from './types';

const MAC_CHROME =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36';
const IPHONE_SAFARI =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1';
const WINDOWS_EDGE =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0';

/** The auth service keeps 64 characters of the user agent. */
const asSent = (userAgent: string) => userAgent.slice(0, 64);

const session = (over: Partial<ActiveSessionItem> = {}): ActiveSessionItem => ({
  id: 'current',
  deviceLabel: asSent(MAC_CHROME),
  locationHint: 'Current session',
  lastActiveAt: '2026-12-28T00:57:43.123456+00:00',
  current: true,
  ...over,
});

describe('describeUserAgent', () => {
  it.each([
    [MAC_CHROME, 'Chrome, macOS'],
    [IPHONE_SAFARI, 'Safari, iPhone'],
    [WINDOWS_EDGE, 'Edge, Windows'],
    ['curl/8.0', undefined],
  ])('names the browser and system of %s', (userAgent, expected) => {
    expect(describeUserAgent(userAgent)).toBe(expected);
  });
});

describe('sessionTitle', () => {
  it('names this browser although the service cut its user agent', () => {
    expect(sessionTitle(session(), MAC_CHROME)).toBe('Chrome, macOS');
  });

  it('does not give another browser the name of this one', () => {
    expect(
      sessionTitle(session({ deviceLabel: asSent(IPHONE_SAFARI) }), MAC_CHROME)
    ).toBe('iPhone');
  });

  it('translates the labels the service sends in English', () => {
    expect(
      sessionTitle(
        session({
          deviceLabel: 'Pending registration session',
          current: false,
        }),
        MAC_CHROME
      )
    ).toBe('Незавершённое добавление passkey');
    expect(
      sessionTitle(session({ deviceLabel: 'Current browser session' }), 'x')
    ).toBe('Этот браузер');
  });

  it('keeps a name that is not a user agent', () => {
    expect(
      sessionTitle(
        session({ deviceLabel: 'Work laptop', current: false }),
        MAC_CHROME
      )
    ).toBe('Work laptop');
  });
});

describe('sessionDescription', () => {
  it('shows a readable date and none of the service hints', () => {
    for (const locationHint of ['Current session', 'Pre-passkey session']) {
      const text = sessionDescription(session({ locationHint }));
      expect(text).toMatch(/^Последняя активность: .*2026/);
      expect(text).not.toMatch(/session|T\d\d:/);
    }
  });

  it('keeps a real place', () => {
    expect(sessionDescription(session({ locationHint: 'Berlin' }))).toMatch(
      /^Berlin · Последняя активность: /
    );
  });

  it('shows a value that is not a date as it came', () => {
    expect(formatSecurityDate('2h ago')).toBe('2h ago');
  });
});
