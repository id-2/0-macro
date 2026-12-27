import { describe, expect, it } from 'vitest';
import { formatMicros, formatReset, parseDollars } from './bot-limit';

describe('amounts', () => {
  it.for([
    ['', null],
    ['  ', null],
    ['10', 10_000_000],
    ['$2.50', 2_500_000],
    ['2,5', 2_500_000],
    ['0', 0],
    ['0.000001', 1],
    ['1000000', 1_000_000_000_000],
    ['1000001', undefined],
    ['-1', undefined],
    ['ten', undefined],
    ['1.2.3', undefined],
  ] as const)('reads %j as %j micro-dollars', ([typed, micros]) => {
    expect(parseDollars(typed)).toBe(micros);
  });

  it('never write a small spend as nothing', () => {
    expect(formatMicros(0, 'en')).toBe('$0.00');
    expect(formatMicros(4, 'en')).toBe('< $0.01');
    expect(formatMicros(12_345_678, 'en')).toBe('$12.35');
  });
});

describe('the reset', () => {
  it('reads by the owner’s clock', () => {
    const midnightUtc = '2026-12-22T00:00:00Z';
    expect(formatReset(midnightUtc, 'Europe/Moscow', 'en-GB')).toMatch(
      /22 December.*\b0?3:00/
    );
    expect(formatReset(midnightUtc, 'America/New_York', 'en-GB')).toMatch(
      /21 December.*19:00/
    );
  });
});
