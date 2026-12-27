import { describe, expect, it } from 'vitest';
import {
  type BotBrowser,
  followRequest,
  type HelpRequest,
  type HelpStatus,
  isScreenLink,
  siteAccess,
  siteFrom,
} from './browser';

function request(status: HelpStatus, id = 'r1'): HelpRequest {
  return {
    id,
    reason: 'Sign in',
    status,
    createdAt: '2026-12-21T10:00:00Z',
    expiresAt: '2026-12-21T10:30:00Z',
  };
}

function browser(current: HelpRequest | null): BotBrowser {
  return {
    available: true,
    session: {
      id: 's1',
      host: 'example.com',
      url: 'https://example.com/login',
      openedAt: '2026-12-21T09:59:00Z',
      state: 'working',
      request: current,
    },
  };
}

const CLOSED: BotBrowser = { available: true, session: null };

describe('the request a chat shows', () => {
  it('leaves out one that was over before the chat opened', () => {
    expect(followRequest(undefined, browser(request('completed')))).toBe(
      undefined
    );
  });

  it.each(['completed', 'cancelled', 'expired', 'interrupted'] as const)(
    'keeps an open one after it ended as %s, and after the browser closed',
    (status) => {
      const open = followRequest(undefined, browser(request('waiting')));
      const over = followRequest(open, browser(request(status)));
      expect(over?.status).toBe(status);
      expect(followRequest(over, CLOSED)?.status).toBe(status);
    }
  );

  it('says it was interrupted when the browser is gone without an answer', () => {
    expect(followRequest(request('waiting'), CLOSED)?.status).toBe(
      'interrupted'
    );
  });

  it.each([
    ['done', 'completed'],
    ['cancelled', 'cancelled'],
  ] as const)('trusts the answer given here: %s', (as, status) => {
    expect(
      followRequest(request('taken'), CLOSED, { id: 'r1', as })?.status
    ).toBe(status);
    expect(
      followRequest(request('taken'), CLOSED, { id: 'other', as })?.status
    ).toBe('interrupted');
  });

  it('gives way to the next open one, and waits out a failed read', () => {
    const next = request('waiting', 'r2');
    expect(followRequest(request('completed'), browser(next))).toBe(next);
    const open = request('waiting');
    expect(followRequest(open, undefined)).toBe(open);
  });
});

it.each([
  ['https://live.browser.run/ui/view?key=1', true],
  ['http://live.browser.run/ui/view', false],
  ['https://browser.run.example.com/', false],
  ['https://notbrowser.run/', false],
  ['javascript:alert(1)//browser.run', false],
  ['/bots', false],
  ['', false],
])('frames only Cloudflare’s live view: %s', (link, framed) => {
  expect(isScreenLink(link)).toBe(framed);
});

it.each([
  [' Example.com ', 'example.com'],
  ['https://shop.example.com/cart?id=1', 'shop.example.com'],
  ['example.com.', 'example.com'],
  ['пример.рф', 'xn--e1afmkfd.xn--p1ai'],
  ['example', undefined],
  ['127.0.0.1', undefined],
  ['my shop', undefined],
  ['', undefined],
])('finds the site in what was typed: %s', (typed, site) => {
  expect(siteFrom(typed)).toBe(site);
});

it('puts each login with its site, and keeps one whose site is off the list', () => {
  const login = {
    savedAt: '2026-12-01T00:00:00Z',
    expiresAt: '2027-01-01T00:00:00Z',
  };
  expect(
    siteAccess(
      [{ site: 'a.com' }, { site: 'b.com' }],
      [
        { site: 'b.com', ...login },
        { site: 'old.com', ...login },
      ]
    )
  ).toEqual([
    { site: 'a.com', login: undefined },
    { site: 'b.com', login },
    { site: 'old.com', unlisted: true, login },
  ]);
});
