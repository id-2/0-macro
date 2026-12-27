import { TZDate } from '@date-fns/tz';

/** A calendar day, `YYYY-MM-DD`, in whatever zone it is read. */
export type Day = string;

const DAY_MS = 86_400_000;

function parts(day: Day): [year: number, month: number, date: number] {
  const [year = 0, month = 1, date = 1] = day.split('-').map(Number);
  return [year, month, date];
}

/** The day it is at `instant` in `zone`. */
export function dayOf(instant: number, zone: string): Day {
  const at = new TZDate(instant, zone);
  const two = (value: number) => String(value).padStart(2, '0');
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
}

export function addDays(day: Day, count: number): Day {
  const [year, month, date] = parts(day);
  return new Date(Date.UTC(year, month - 1, date) + count * DAY_MS)
    .toISOString()
    .slice(0, 10);
}

/** `day` and the ones after it, `count` in all. */
export function daysFrom(day: Day, count: number): Day[] {
  return Array.from({ length: count }, (_, index) => addDays(day, index));
}

/** 0 is Sunday. */
export function weekday(day: Day): number {
  const [year, month, date] = parts(day);
  return new Date(Date.UTC(year, month - 1, date)).getUTCDay();
}

/** The Monday of the week `day` is in. */
export function weekStart(day: Day): Day {
  return addDays(day, -((weekday(day) + 6) % 7));
}

/** A clock time of `day` in `zone`; none where the clock jumps over it. */
export function instantOn(
  day: Day,
  zone: string,
  hour: number,
  minute = 0,
  second = 0
): number | undefined {
  const [year, month, date] = parts(day);
  const at = new TZDate(year, month - 1, date, hour, minute, second, zone);
  return at.getHours() === hour ? at.getTime() : undefined;
}

/** When `day` starts and ends in `zone`: 23 or 25 hours apart when the clocks
 *  change. */
export function dayBounds(
  day: Day,
  zone: string
): { from: number; to: number } {
  const midnight = (one: Day) => {
    const [year, month, date] = parts(one);
    return new TZDate(year, month - 1, date, zone).getTime();
  };
  return { from: midnight(day), to: midnight(addDays(day, 1)) };
}
