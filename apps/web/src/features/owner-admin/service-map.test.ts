import { describe, expect, it } from 'vitest';
import { diffRows, formatDateTime, formatUsd } from './present';
import {
  lastObservation,
  measuredErrors,
  serviceMapSchema,
} from './service-map';

const service = (scenarios: unknown[], rest: object = {}) => {
  const [row] = serviceMapSchema.parse({
    rows: [{ service: 'mail', scenarios, ...rest }],
  }).rows;
  if (!row) throw new Error('The map lost its row');
  return row;
};

describe('service map', () => {
  it('reads a server that sends no status as unknown, never as down', () => {
    expect(service([]).status).toBe('unknown');
    expect(service([], { status: 'on_fire' }).status).toBe('unknown');
  });

  it('counts errors only where the source records them', () => {
    expect(
      measuredErrors(service([{ id: 'search.queries', state: 'unknown' }]))
    ).toBeUndefined();
    expect(
      measuredErrors(
        service([
          { id: 'mail.receive_imap', state: 'available', errors: 0 },
          { id: 'mail.receive_rox', state: 'available', errors: null },
        ])
      )
    ).toBe(0);
    expect(
      measuredErrors(
        service([
          { id: 'mail.receive_imap', state: 'degraded', errors: 2 },
          { id: 'mail.send', state: 'failing', errors: 3 },
        ])
      )
    ).toBe(5);
  });

  it('takes the latest moment of any scenario, good or bad', () => {
    expect(
      lastObservation(
        service([
          {
            id: 'mail.send',
            state: 'degraded',
            last_ok_at: '2026-12-27T10:00:00Z',
            last_error_at: '2026-12-27T14:30:00+03:00',
          },
        ])
      )
    ).toBe('2026-12-27T14:30:00+03:00');
    expect(lastObservation(service([]))).toBeUndefined();
  });
});

describe('command preview', () => {
  it('pairs nested values by their path, new and removed ones included', () => {
    expect(
      diffRows(
        { limits: { day: 5 }, old: 1 },
        { limits: { day: 7 }, tier: 'free' }
      )
    ).toEqual([
      { path: 'limits.day', before: 5, after: 7 },
      { path: 'old', before: 1, after: undefined },
      { path: 'tier', before: undefined, after: 'free' },
    ]);
    expect(diffRows(null, { a: 0 })).toEqual([
      { path: 'a', before: undefined, after: 0 },
    ]);
  });
});

describe('readable values', () => {
  it('names the zone of a moment and refuses what is no date', () => {
    const text = formatDateTime('2026-12-27T22:30:00Z', 'Europe/Moscow');
    expect(text).toContain('28');
    expect(text).toContain('01:30');
    expect(formatDateTime('soon', 'UTC')).toBeUndefined();
  });

  it('never shows a small real cost as zero', () => {
    expect(formatUsd(0.000123)).toContain('0,000123');
    expect(formatUsd(12.5)).toContain('12,50');
  });
});
