import type { Consumption } from '@service-auth/generated/schemas/consumption';
import type { MemberConsumption } from '@service-auth/generated/schemas/memberConsumption';
import type { TeamConsumption } from '@service-auth/generated/schemas/teamConsumption';

/** Whole days in UTC as YYYY-MM-DD, both included. */
export type ConsumptionPeriod = { from: string; to: string };

export type PeriodChoice = 'thisMonth' | 'lastMonth' | 'custom';

/** The longest period the server adds up. */
export const MAX_PERIOD_DAYS = 366;

const DAY_MS = 24 * 60 * 60 * 1000;

const utcDay = (date: Date) => date.toISOString().slice(0, 10);

export const utcToday = (now: Date) => utcDay(now);

/** From the first of the month to today: later days have nothing yet. */
export function thisMonth(now: Date): ConsumptionPeriod {
  const today = utcDay(now);
  return { from: `${today.slice(0, 7)}-01`, to: today };
}

export function lastMonth(now: Date): ConsumptionPeriod {
  const year = now.getUTCFullYear();
  const month = now.getUTCMonth();
  return {
    from: utcDay(new Date(Date.UTC(year, month - 1, 1))),
    to: utcDay(new Date(Date.UTC(year, month, 0))),
  };
}

/** Moves one end of a period and takes the other along if they would cross. */
export function movePeriodEnd(
  period: ConsumptionPeriod,
  end: keyof ConsumptionPeriod,
  day: string
): ConsumptionPeriod {
  const moved = { ...period, [end]: day };
  return moved.from <= moved.to ? moved : { from: day, to: day };
}

export const isPeriodTooLong = ({ from, to }: ConsumptionPeriod) =>
  (Date.parse(to) - Date.parse(from)) / DAY_MS + 1 > MAX_PERIOD_DAYS;

/** Everything a cost line has to say, so a missing price never reads as $0. */
export type Cost =
  | { kind: 'known'; usd: number }
  /** Some calls have no price, so `usd` is less than what was spent. */
  | { kind: 'partial'; usd: number; unpriced: number }
  | { kind: 'unknown'; unpriced: number };

const NANO = 1_000_000_000;

export function costOf(used: Consumption): Cost {
  const usd = used.costNanoUsd / NANO;
  const unpriced = used.unpricedCalls;
  if (unpriced === 0) return { kind: 'known', usd };
  return usd > 0
    ? { kind: 'partial', usd, unpriced }
    : { kind: 'unknown', unpriced };
}

export const browserUsd = (used: Consumption) => used.browserCostNanoUsd / NANO;

export const isNothingUsed = (used: Consumption) =>
  used.calls === 0 && used.costNanoUsd === 0 && used.unpricedCalls === 0;

/** Why a person's figures cover less than the period, if they do. */
export type Coverage =
  | { kind: 'whole' }
  | { kind: 'since'; at: string }
  /** It was never recorded when they joined, so nothing is counted. */
  | { kind: 'unrecorded' };

export function memberCoverage(
  member: Pick<MemberConsumption, 'countedSince'>,
  report: Pick<TeamConsumption, 'from' | 'recordedSince'>
): Coverage {
  const since = member.countedSince;
  if (!since) return { kind: 'unrecorded' };
  const at = Date.parse(since);
  // The team's own start of records is said once, above everyone.
  const recorded = report.recordedSince ? Date.parse(report.recordedSince) : 0;
  const start = Math.max(Date.parse(report.from), recorded);
  return at > start ? { kind: 'since', at: since } : { kind: 'whole' };
}

/** When the team's records start, if that is after the period does. */
export function recordsStartLate(
  report: Pick<TeamConsumption, 'from' | 'recordedSince'>
): string | undefined {
  const since = report.recordedSince;
  if (!since) return undefined;
  return Date.parse(since) > Date.parse(report.from) ? since : undefined;
}
