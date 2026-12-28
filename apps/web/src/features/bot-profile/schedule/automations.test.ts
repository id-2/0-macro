import { describe, expect, it } from 'vitest';
import {
  type Automation,
  type AutomationRuns,
  type AutomationTrigger,
  comparable,
  forecast,
  guessCost,
  laneOf,
  lastDay,
  overlaps,
  runsOn,
} from './automations';
import { firingsBetween, firingsOn, parseCron } from './cron';
import { dayBounds, dayOf, weekStart } from './days';

const at = Date.parse;
const HOUR_MS = 3_600_000;
const TODAY = '2026-12-21';
const NOW = at('2026-12-21T12:00:00Z');

function automation(
  id: string,
  triggers: AutomationTrigger[],
  rest: Partial<Automation> = {}
): Automation {
  return {
    id,
    name: id,
    createdAt: '2026-12-01T00:00:00Z',
    enabled: true,
    finished: false,
    priority: 'normal',
    blockReasons: [],
    triggers,
    ...rest,
  };
}

const cron = (expression: string, timeZone = 'UTC'): AutomationTrigger => ({
  kind: 'schedule',
  cron: expression,
  timeZone,
});

const costs = (medianMicros: number) => ({
  samples: 10,
  medianMicros,
  lowestMicros: 0,
  highestMicros: medianMicros,
});

describe('a guess before the first run', () => {
  const onMail: AutomationTrigger = {
    kind: 'event',
    events: ['email.message_received'],
  };
  const hourly = automation('hourly', [cron('0 0 * * * *')]);
  const mail = automation('mail', [onMail]);

  it('goes by automations started the same way, else by all', () => {
    expect(comparable([onMail], [hourly, mail])).toEqual([mail]);
    expect(comparable([cron('0 0 9 * * *')], [hourly, mail])).toEqual([hourly]);
    expect(comparable([onMail], [hourly])).toEqual([hourly]);
  });

  it('is the middle of what their usual runs cost', () => {
    expect(guessCost([costs(900), costs(100), null, costs(200)])).toEqual({
      micros: 200,
      basis: 3,
    });
    expect(guessCost([costs(100), costs(200)])).toEqual({
      micros: 150,
      basis: 2,
    });
    expect(guessCost([null, undefined])).toBeUndefined();
  });
});

describe('cron times', () => {
  it('does not silently discard extra steps or range limits', () => {
    expect(parseCron('0 */5/2 8 * * *')).toBeUndefined();
    expect(parseCron('0 0 8-9-10 * * *')).toBeUndefined();
  });

  it('accepts complete names and abbreviations, never arbitrary prefixes', () => {
    const full = parseCron('0 0 8 * January Friday');
    expect(full).toBeDefined();
    expect(full).toEqual(parseCron('0 0 8 * JAN FRI'));
    expect(parseCron('0 0 8 * Januaryy FRI')).toBeUndefined();
    expect(parseCron('0 0 8 * JAN FRIDGE')).toBeUndefined();
  });

  const times = (expression: string, zone: string, day: string) => {
    const read = parseCron(expression);
    if (!read) throw new Error(`Unreadable: ${expression}`);
    const { from, to } = dayBounds(day, zone);
    return firingsBetween(read, zone, from, to).map((time) =>
      new Date(time).toISOString()
    );
  };

  it('counts weekdays from Sunday as 1', () => {
    // 21 December 2026 is a Monday.
    expect(times('0 30 9 * * 2-6', 'UTC', TODAY)).toEqual([
      '2026-12-21T09:30:00.000Z',
    ]);
    expect(times('0 30 9 * * MON', 'UTC', TODAY)).toHaveLength(1);
    expect(times('0 30 9 * * 1', 'UTC', TODAY)).toEqual([]);
  });

  it('reads steps, ranges, lists, months and years', () => {
    expect(times('0 0/20 8-9 * * *', 'UTC', TODAY)).toHaveLength(6);
    expect(times('0 0 6,18 21 DEC * 2026', 'UTC', TODAY)).toHaveLength(2);
    expect(times('0 0 6 21 12 * 2027', 'UTC', TODAY)).toEqual([]);
  });

  it('needs both the day of the month and the weekday to match', () => {
    expect(times('0 0 9 21 * 2', 'UTC', TODAY)).toHaveLength(1);
    expect(times('0 0 9 21 * 3', 'UTC', TODAY)).toEqual([]);
  });

  it('follows its own zone over a change of the clocks', () => {
    // Berlin goes from 02:00 to 03:00 on 29 March 2026.
    expect(times('0 0 9 * * *', 'Europe/Berlin', '2026-03-28')).toEqual([
      '2026-03-28T08:00:00.000Z',
    ]);
    expect(times('0 0 9 * * *', 'Europe/Berlin', '2026-03-29')).toEqual([
      '2026-03-29T07:00:00.000Z',
    ]);
    expect(times('0 30 2 * * *', 'Europe/Berlin', '2026-03-29')).toEqual([]);
  });

  it.for([
    '0 9 * * *',
    '0 0 25 * * *',
    '0 0 9 * * 0',
    'daily',
    '0 */0 9 * * *',
  ])('does not guess at %s', (expression) => {
    expect(parseCron(expression)).toBeUndefined();
  });

  it('counts a firing every minute without listing it', () => {
    const everyMinute = parseCron('0 * * * * *');
    expect(everyMinute && firingsOn(everyMinute, TODAY)).toBe(1440);
  });
});

describe('days', () => {
  it('belong to the owner’s zone', () => {
    expect(dayOf(at('2026-12-21T21:30:00Z'), 'Europe/Moscow')).toBe(
      '2026-12-22'
    );
    expect(dayOf(at('2026-12-21T02:00:00Z'), 'America/New_York')).toBe(
      '2026-12-20'
    );
  });

  it('start their week on Monday', () => {
    expect(weekStart('2026-12-27')).toBe('2026-12-21');
    expect(weekStart('2026-12-21')).toBe('2026-12-21');
  });
});

describe('the lanes', () => {
  const daily = automation('daily', [cron('0 0 9 * * *')]);
  const once = automation('once', [
    { kind: 'once', at: '2026-12-21T15:00:00Z' },
  ]);
  const onMail = automation('mail', [
    { kind: 'event', events: ['email.message_received'] },
  ]);
  const lane = (all: Automation[], kind: 'schedule' | 'once' | 'event') =>
    laneOf(all, kind, [TODAY], 'UTC').map(({ id }) => id);

  it('hold each kind apart, and one with two triggers in both', () => {
    const both = automation('both', [
      cron('0 0 8 * * *'),
      { kind: 'event', events: ['call.ended'] },
    ]);
    const all = [daily, once, onMail, both];
    expect(lane(all, 'schedule')).toEqual(['both', 'daily']);
    expect(lane(all, 'once')).toEqual(['once']);
    expect(lane(all, 'event')).toEqual(['both', 'mail']);
  });

  it('keep a one-off that has run on its own day only', () => {
    const done = automation(
      'done',
      [{ kind: 'once', at: '2026-12-20T15:00:00Z' }],
      { finished: true }
    );
    expect(laneOf([done], 'once', ['2026-12-20'], 'UTC')).toEqual([done]);
    expect(laneOf([done], 'once', [TODAY], 'UTC')).toEqual([]);
    expect(laneOf([done], 'once', ['2026-12-19', '2026-12-20'], 'UTC')).toEqual(
      [done]
    );
  });

  it('show another zone’s schedule by the owner’s clock', () => {
    const newYork = automation('ny', [
      cron('0 0 20 * * *', 'America/New_York'),
    ]);
    expect(runsOn(newYork, 'schedule', TODAY, 'Europe/Moscow')?.times).toEqual([
      at('2026-12-21T01:00:00Z'),
    ]);
  });

  it('show no run from before the automation was made', () => {
    const young = automation('young', [cron('0 0 9,15 * * *')], {
      createdAt: '2026-12-21T12:00:00Z',
    });
    expect(runsOn(young, 'schedule', TODAY, 'UTC')?.times).toEqual([
      at('2026-12-21T15:00:00Z'),
    ]);
    expect(runsOn(young, 'schedule', '2026-12-20', 'UTC')).toBeUndefined();
  });

  it('draw frequent runs as one stretch', () => {
    const often = automation('often', [cron('0 */10 9-17 * * *')]);
    expect(runsOn(often, 'schedule', TODAY, 'UTC')).toEqual({
      count: 54,
      times: [],
      from: at('2026-12-21T09:00:00Z'),
      to: at('2026-12-21T17:50:00Z'),
    });
  });
});

describe('events of the last 24 hours', () => {
  it('counts runs apart from dropped events and leaves older ones out', () => {
    const firings = [
      { at: NOW - HOUR_MS, skipped: false },
      { at: NOW - 2 * HOUR_MS, skipped: true },
      { at: NOW - 23 * HOUR_MS, skipped: false },
      { at: NOW - 25 * HOUR_MS, skipped: false },
    ];
    expect(lastDay(firings, NOW)).toEqual({ ran: 2, skipped: 1 });
  });
});

describe('the forecast', () => {
  const when = { day: TODAY, zone: 'UTC', now: NOW };
  const known = (all: Automation[], runs: Partial<AutomationRuns> = {}) => ({
    costs: Object.fromEntries(all.map(({ id }) => [id, costs(100)])),
    firings: {},
    ...runs,
  });

  it('is the sum over the automations that are on', () => {
    const daily = automation('daily', [cron('0 0 9 * * *')]);
    const mondays = automation('mondays', [cron('0 0 9,17 * * 2')]);
    const held = automation('held', [cron('0 0 7 * * *')], {
      blockReasons: ['daily_limit'],
    });
    const off = automation('off', [cron('0 0 9 * * *')], { enabled: false });
    const done = automation(
      'done',
      [{ kind: 'once', at: '2026-12-21T08:00:00Z' }],
      { finished: true }
    );
    const all = [daily, mondays, held, off, done];
    const each = all.map((one) => forecast([one], known(all), when));
    const total = forecast(all, known(all), when);

    expect(total).toEqual({ dayMicros: 400, monthMicros: 7000, unknown: 0 });
    expect(each.reduce((sum, one) => sum + one.dayMicros, 0)).toBe(400);
    expect(each.reduce((sum, one) => sum + one.monthMicros, 0)).toBe(7000);
  });

  it('expects events at the pace of the last 24 hours', () => {
    const mail = automation('mail', [
      { kind: 'event', events: ['email.message_received'] },
    ]);
    const firings = {
      mail: [
        { at: NOW - HOUR_MS, skipped: false },
        { at: NOW - 2 * HOUR_MS, skipped: false },
        { at: NOW - 3 * HOUR_MS, skipped: true },
      ],
    };
    expect(forecast([mail], known([mail], { firings }), when)).toEqual({
      dayMicros: 200,
      monthMicros: 6000,
      unknown: 0,
    });
  });

  it('says how many automations have no run to go by', () => {
    const daily = automation('daily', [cron('0 0 9 * * *')]);
    const fresh = automation('fresh', [cron('0 0 9 * * *')]);
    const runs = { costs: { daily: costs(100), fresh: null }, firings: {} };
    expect(forecast([daily, fresh], runs, when)).toMatchObject({
      dayMicros: 100,
      unknown: 1,
    });
  });
});

describe('two bots on one event', () => {
  const mine = (rest: Partial<Automation> & { inboxes?: string[] } = {}) =>
    automation(
      'mine',
      [
        {
          kind: 'event',
          events: ['email.message_received'],
          inboxes: rest.inboxes,
        },
      ],
      rest
    );
  const theirs = (inboxes?: string[], enabled = true) => ({
    id: 'other',
    name: 'theirs',
    botName: 'Sales',
    enabled,
    triggers: [
      {
        kind: 'event' as const,
        events: ['call.ended', 'email.message_received'] as const,
        inboxes,
      },
    ],
  });

  it('are found while both are on', () => {
    const found = overlaps({ own: [mine()], others: [theirs()] });
    expect(found.map(({ event }) => event)).toEqual(['email.message_received']);
    expect(
      overlaps({ own: [mine({ enabled: false })], others: [theirs()] })
    ).toEqual([]);
    expect(
      overlaps({ own: [mine()], others: [theirs(undefined, false)] })
    ).toEqual([]);
  });

  it('are no overlap when they watch different inboxes', () => {
    const own = [mine({ inboxes: ['a', 'b'] })];
    expect(overlaps({ own, others: [theirs(['c'])] })).toEqual([]);
    expect(overlaps({ own, others: [theirs(['b', 'c'])] })).toHaveLength(1);
    expect(overlaps({ own, others: [theirs()] })).toHaveLength(1);
  });
});
