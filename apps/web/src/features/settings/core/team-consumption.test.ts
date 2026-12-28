import type { Consumption } from '@service-auth/generated/schemas/consumption';
import { describe, expect, it } from 'vitest';
import {
  costOf,
  isPeriodTooLong,
  lastMonth,
  memberCoverage,
  movePeriodEnd,
  recordsStartLate,
  thisMonth,
} from './team-consumption';

const USED: Consumption = {
  calls: 0,
  inputTokens: 0,
  outputTokens: 0,
  cachedTokens: 0,
  audioMs: 0,
  costNanoUsd: 0,
  browserCostNanoUsd: 0,
  unpricedCalls: 0,
  ownKeyCalls: 0,
};

describe('periods', () => {
  it('counts months in UTC, whatever the viewer’s own day is', () => {
    // Already 1 January in Moscow, still December in UTC.
    expect(thisMonth(new Date('2027-01-01T01:30:00+03:00'))).toEqual({
      from: '2026-12-01',
      to: '2026-12-31',
    });
    expect(thisMonth(new Date('2027-01-01T00:00:00Z'))).toEqual({
      from: '2027-01-01',
      to: '2027-01-01',
    });
  });

  it('takes the whole of last month, over a new year and in a leap year', () => {
    expect(lastMonth(new Date('2027-01-15T00:00:00Z'))).toEqual({
      from: '2026-12-01',
      to: '2026-12-31',
    });
    expect(lastMonth(new Date('2028-03-31T00:00:00Z'))).toEqual({
      from: '2028-02-01',
      to: '2028-02-29',
    });
  });

  it('never lets one end pass the other', () => {
    const period = { from: '2026-12-05', to: '2026-12-10' };
    expect(movePeriodEnd(period, 'from', '2026-12-20')).toEqual({
      from: '2026-12-20',
      to: '2026-12-20',
    });
    expect(movePeriodEnd(period, 'to', '2026-12-07')).toEqual({
      from: '2026-12-05',
      to: '2026-12-07',
    });
  });

  it('allows the longest period the server does and not a day more', () => {
    expect(isPeriodTooLong({ from: '2026-01-01', to: '2027-01-01' })).toBe(
      false
    );
    expect(isPeriodTooLong({ from: '2026-01-01', to: '2027-01-02' })).toBe(
      true
    );
  });
});

describe('cost', () => {
  it('tells a missing price from a cost of zero', () => {
    expect(costOf(USED)).toEqual({ kind: 'known', usd: 0 });
    expect(costOf({ ...USED, unpricedCalls: 2 })).toEqual({
      kind: 'unknown',
      unpriced: 2,
    });
    expect(
      costOf({ ...USED, costNanoUsd: 1_500_000_000, unpricedCalls: 2 })
    ).toEqual({ kind: 'partial', usd: 1.5, unpriced: 2 });
  });
});

describe('what a report covers', () => {
  const report = { from: '2026-12-01', recordedSince: '2026-12-15T04:11:00Z' };

  it('says the team’s own late start once, not for each person', () => {
    expect(recordsStartLate(report)).toBe(report.recordedSince);
    expect(
      memberCoverage({ countedSince: report.recordedSince }, report)
    ).toEqual({ kind: 'whole' });
  });

  it('marks people who joined later or were never recorded', () => {
    expect(
      memberCoverage({ countedSince: '2026-12-20T00:00:00Z' }, report)
    ).toEqual({ kind: 'since', at: '2026-12-20T00:00:00Z' });
    expect(memberCoverage({ countedSince: null }, report)).toEqual({
      kind: 'unrecorded',
    });
  });

  it('has nothing to say when the records are older than the period', () => {
    expect(
      recordsStartLate({ ...report, recordedSince: '2026-11-01T00:00:00Z' })
    ).toBeUndefined();
  });
});
