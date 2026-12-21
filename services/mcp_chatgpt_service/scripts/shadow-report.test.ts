import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import {
  GATE,
  type ShadowCall,
  searchSpans,
  shadowCall,
  shadowQuery,
  shadowReport,
} from './shadow-report';

const DAY = 86_400_000;
const T0 = Date.parse('2026-12-01T00:00:00Z');
const KEYS = { apiKey: 'api', appKey: 'app', site: 'datadog.test' };
const REVISION = 'a1b2c3d4e5f6';

function calls(
  count: number,
  call: Omit<ShadowCall, 'start' | 'profiles'> & { profiles?: string },
  spread = 0
): ShadowCall[] {
  return Array.from({ length: count }, (_, i) => ({
    profiles: REVISION,
    ...call,
    start: T0 + (count > 1 ? (i * spread) / (count - 1) : 0),
  }));
}

describe('shadowCall', () => {
  test('reads the policy labels from a Datadog span event', () => {
    expect(
      shadowCall({
        start_timestamp: '2026-12-01T00:00:00Z',
        custom: {
          mcp: {
            operation: 'Document.delete',
            outcome: 'forbidden',
            policy: { mode: 'shadow', decision: 'confirm', reason: 'mapped', profiles: 'a1b2c3d4e5f6' },
          },
        },
      })
    ).toEqual({
      start: T0,
      operation: 'Document.delete',
      decision: 'confirm',
      outcome: 'forbidden',
      profiles: 'a1b2c3d4e5f6',
    });
  });

  test('a tool without an operation counts under its tool name; missing labels read as unknown and no profiles', () => {
    expect(
      shadowCall({
        start_timestamp: '2026-12-01T00:00:00Z',
        custom: { mcp: { tool: 'people_read', policy: { decision: 'deny' } } },
      })
    ).toMatchObject({ operation: 'people_read', outcome: 'unknown', profiles: 'none' });
  });

  test('a label value the Worker never writes makes the span unreadable', () => {
    const span = (mcp: object, start: unknown = '2026-12-01T00:00:00Z') =>
      shadowCall({ start_timestamp: start, custom: { mcp } });
    for (const outcome of ['__proto__', 'unknown', ['ok'], null])
      expect(span({ outcome, policy: { decision: 'allow' } })).toBeUndefined();
    expect(span({ outcome: 'ok', policy: { decision: 'allow', profiles: ['x'] } })).toBeUndefined();
    expect(span({ outcome: 'ok', policy: { decision: 'allow' } }, ['2026-12-01T00:00:00Z'])).toBeUndefined();
  });

  test('a span without a decision or a start is not a shadow call', () => {
    expect(
      shadowCall({ start_timestamp: '2026-12-01T00:00:00Z', custom: { mcp: { outcome: 'ok' } } })
    ).toBeUndefined();
    expect(
      shadowCall({ custom: { mcp: { policy: { decision: 'allow' } } } })
    ).toBeUndefined();
  });
});

describe('shadowReport', () => {
  // Every window below ends by T0 + 7 days; the report is read right after.
  beforeEach(() => {
    vi.spyOn(Date, 'now').mockReturnValue(T0 + GATE.minDays * DAY + 1000);
  });
  afterEach(() => {
    vi.restoreAllMocks();
  });

  /** A report for the revision every call in `calls()` carries. */
  function measure(window: ShadowCall[], options: { now?: number; malformed?: number } = {}) {
    return shadowReport('production', window, { revision: REVISION, ...options });
  }

  test('a false block is a deny or confirm on a call that would otherwise succeed, rated over those calls', () => {
    const report = measure([
      ...calls(6, { operation: 'Document.permission', decision: 'allow', outcome: 'ok' }),
      ...calls(2, { operation: 'Team.list', decision: 'deny', outcome: 'ok' }),
      ...calls(1, { operation: 'Document.delete', decision: 'confirm', outcome: 'ok' }),
      ...calls(1, { operation: 'Document.delete', decision: 'confirm', outcome: 'forbidden' }),
      ...calls(1, { operation: 'Team.list', decision: 'deny', outcome: 'internal' }),
    ]);
    expect(report).toMatchObject({
      calls: 11,
      succeeded: 9,
      falseBlocks: 3,
      falseBlockRate: 3 / 9,
      outcomes: {
        allow: { ok: 6 },
        confirm: { ok: 1, forbidden: 1 },
        deny: { ok: 2, internal: 1 },
      },
    });
    expect(report.operations).toEqual([
      {
        operation: 'Team.list',
        calls: 3,
        unmeasured: 0,
        succeeded: 2,
        falseBlocks: 2,
        falseBlockRate: 1,
        decisions: { allow: 0, confirm: 0, deny: 3 },
      },
      {
        operation: 'Document.delete',
        calls: 2,
        unmeasured: 0,
        succeeded: 1,
        falseBlocks: 1,
        falseBlockRate: 1,
        decisions: { allow: 0, confirm: 2, deny: 0 },
      },
      {
        operation: 'Document.permission',
        calls: 6,
        unmeasured: 0,
        succeeded: 6,
        falseBlocks: 0,
        falseBlockRate: 0,
        decisions: { allow: 6, confirm: 0, deny: 0 },
      },
    ]);
  });

  test('a call without an outcome only ever counts against the gate', () => {
    const blocked = measure([
      ...calls(1, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, 0),
      ...calls(499, { operation: 'B.read', decision: 'deny', outcome: 'unknown' }, GATE.minDays * DAY),
    ]);
    expect(blocked).toMatchObject({ succeeded: 500, falseBlocks: 499, unmeasured: 499 });
    expect(blocked.gate.unmet).toEqual(['calls', 'days', 'falseBlockRate', 'stale']);

    // A blocked call without an outcome cannot complete the minimum or the window.
    const stretched = measure([
      ...calls(499, { operation: 'A.read', decision: 'allow', outcome: 'ok' }),
      ...calls(1, { operation: 'B.read', decision: 'deny', outcome: 'unknown' }, 0).map((call) => ({
        ...call,
        start: T0 + GATE.minDays * DAY,
      })),
    ]);
    expect(stretched.gate.unmet).toEqual(['calls', 'days', 'stale']);

    const diluted = measure([
      ...calls(49, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY),
      ...calls(1, { operation: 'B.read', decision: 'deny', outcome: 'ok' }),
      ...calls(450, { operation: 'A.read', decision: 'allow', outcome: 'unknown' }),
    ]);
    expect(diluted).toMatchObject({ succeeded: 50, falseBlocks: 1, falseBlockRate: 0.02 });
    expect(diluted.gate.unmet).toEqual(['calls', 'falseBlockRate']);

    const padded = measure([
      ...calls(1, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, 0),
      ...calls(499, { operation: 'A.read', decision: 'allow', outcome: 'unknown' }, GATE.minDays * DAY),
    ]);
    // Unmeasured calls neither fill the minimum nor stretch the window.
    expect(padded).toMatchObject({ calls: 500, unmeasured: 499, falseBlockRate: 0 });
    expect(padded.window).toMatchObject({ days: 0, activeDays: 1 });
    expect(padded.gate.unmet).toEqual(['calls', 'days', 'stale']);
  });

  test('a window that ended more than a day ago does not measure the deployed profiles', () => {
    const window = [
      ...calls(500, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY),
    ];
    expect(measure(window).gate.met).toBe(true);
    expect(
      measure(window, { now: T0 + (GATE.minDays + 2) * DAY }).gate.unmet
    ).toEqual(['stale']);
  });

  test('the gate is met at its bounds: 500 calls over 7 days with 1% false blocks', () => {
    const report = measure([
      ...calls(495, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY),
      ...calls(5, { operation: 'B.read', decision: 'deny', outcome: 'ok' }),
    ]);
    expect(report.gate).toMatchObject({ met: true, unmet: [] });
    expect(report.window).toEqual({
      first: '2026-12-01T00:00:00.000Z',
      last: '2026-12-08T00:00:00.000Z',
      days: 7,
      activeDays: 8,
    });
  });

  test('the gate names every bound a short, small, noisy or profile-less window misses', () => {
    const report = measure([
      ...calls(400, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY - 1000),
      ...calls(5, { operation: 'B.read', decision: 'deny', outcome: 'ok', profiles: 'none' }),
    ]);
    expect(report.window.days).toBe(6.99);
    expect(report.profiles).toEqual({ a1b2c3d4e5f6: 400, none: 5 });
    expect(report.gate).toMatchObject({
      met: false,
      unmet: ['calls', 'days', 'falseBlockRate', 'profiles'],
    });
    expect(measure([]).gate.unmet).toEqual([
      'calls',
      'days',
      'falseBlockRate',
    ]);
  });

  test('calls decided by two profile revisions do not measure either', () => {
    const report = measure([
      ...calls(500, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY),
      ...calls(1, { operation: 'A.read', decision: 'allow', outcome: 'ok', profiles: 'ffffffffffff' }),
    ]);
    expect(report.gate.unmet).toEqual(['profiles']);
  });

  test('a window measured under other profiles than enforce will use does not pass', () => {
    const window = calls(500, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY);
    for (const revision of [undefined, 'ffffffffffff'])
      expect(shadowReport('production', window, { revision }).gate.unmet).toEqual(['profiles']);
  });

  test('an unreadable span or a hostile label fails the gate instead of vanishing', () => {
    const window = calls(500, { operation: 'A.read', decision: 'allow', outcome: 'ok' }, GATE.minDays * DAY);
    expect(measure(window, { malformed: 1 }).gate.unmet).toEqual(['malformed']);

    const proto = measure([
      ...window,
      ...calls(1, { operation: 'A.read', decision: 'allow', outcome: 'ok', profiles: '__proto__' }),
    ]);
    expect(proto.profiles).toEqual({ [REVISION]: 500, ['__proto__']: 1 });
    expect(proto.gate.unmet).toEqual(['profiles']);
  });
});

describe('searchSpans', () => {
  test('pages through span search with both keys and returns every span in order', async () => {
    const bodies: unknown[] = [];
    const headers: Headers[] = [];
    const pages = [
      { data: [{ attributes: { n: 1 } }, { attributes: { n: 2 } }], meta: { status: 'done', page: { after: 'next' } } },
      { data: [{ attributes: { n: 3 } }], meta: { status: 'done', page: {} } },
    ];
    const spans = await searchSpans(
      shadowQuery('development'),
      '2026-12-01T00:00:00.000Z',
      '2026-12-08T00:00:00.000Z',
      KEYS,
      async (url, init) => {
        expect(url).toBe('https://api.datadog.test/api/v2/spans/events/search');
        headers.push(new Headers(init.headers));
        bodies.push(JSON.parse(String(init.body)));
        return Response.json(pages[bodies.length - 1]);
      }
    );
    expect(spans).toEqual([{ n: 1 }, { n: 2 }, { n: 3 }]);
    expect(headers.map((h) => [h.get('dd-api-key'), h.get('dd-application-key')])).toEqual([
      ['api', 'app'],
      ['api', 'app'],
    ]);
    expect(bodies).toMatchObject([
      {
        data: {
          attributes: {
            filter: {
              query:
                'service:mcp-chatgpt-worker env:development resource_name:mcp_chatgpt.tool_call @mcp.policy.mode:shadow',
            },
            page: { limit: 1000 },
          },
        },
      },
      { data: { attributes: { page: { cursor: 'next' } } } },
    ]);
  });

  test('a timed-out, warned or malformed page fails the search instead of undercounting', async () => {
    for (const page of [
      { data: [{ attributes: {} }], meta: { status: 'timeout' } },
      { data: [{ attributes: {} }], meta: { status: 'done', warnings: [{ code: 'x' }] } },
      { data: [{ attributes: {} }] },
      { meta: { status: 'done' } },
    ])
      await expect(
        searchSpans('q', 'a', 'b', KEYS, async () => Response.json(page))
      ).rejects.toThrow('incomplete page');
  });

  test('a repeated cursor stops the search instead of looping', async () => {
    await expect(
      searchSpans('q', 'a', 'b', KEYS, async () =>
        Response.json({ data: [], meta: { status: 'done', page: { after: 'same' } } })
      )
    ).rejects.toThrow('repeated a page cursor');
  });

  test('a failed or unreadable search names only its status, never the body', async () => {
    await expect(
      searchSpans('q', 'a', 'b', KEYS, async () =>
        new Response('secret detail', { status: 403 })
      )
    ).rejects.toThrow(/^Datadog span search failed: HTTP 403$/);
    await expect(
      searchSpans('q', 'a', 'b', KEYS, async () => new Response('secret detail'))
    ).rejects.toThrow(/^Datadog span search returned invalid JSON$/);
  });
});
