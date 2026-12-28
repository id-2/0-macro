import { addDays, type Day, dayOf, instantOn, weekday } from './days';

/**
 * A cron expression as the scheduler reads it: second, minute, hour, day,
 * month, weekday (1 is Sunday) and an optional year. A day has to match both
 * its day and its weekday field.
 */
export type Cron = {
  seconds: number[];
  minutes: number[];
  hours: number[];
  days: Set<number>;
  months: Set<number>;
  weekdays: Set<number>;
  /** Undefined for every year. */
  years?: Set<number>;
};

const MONTHS =
  'JANUARY FEBRUARY MARCH APRIL MAY JUNE JULY AUGUST SEPTEMBER OCTOBER NOVEMBER DECEMBER'.split(
    ' '
  );
const WEEKDAYS =
  'SUNDAY MONDAY TUESDAY WEDNESDAY THURSDAY FRIDAY SATURDAY'.split(' ');

/** The values one field matches, or undefined when it can't be read. */
function readField(
  field: string,
  least: number,
  most: number,
  names: readonly string[] = []
): number[] | undefined {
  const value = (text: string) => {
    const word = text.toUpperCase();
    const named = names.findIndex(
      (name) => word === name || word === name.slice(0, 3)
    );
    if (named >= 0) return named + 1;
    const number = /^\d+$/.test(text) ? Number(text) : Number.NaN;
    return number >= least && number <= most ? number : undefined;
  };

  const values = new Set<number>();
  for (const part of field.split(',')) {
    if (!/^[^/-]+(?:-[^/-]+)?(?:\/\d+)?$/.test(part)) return undefined;
    const [range = '', stepText] = part.split('/');
    const step = stepText === undefined ? 1 : Number(stepText);
    if (!Number.isInteger(step) || step < 1) return undefined;

    let from: number | undefined = least;
    let to: number | undefined = most;
    if (range !== '*' && range !== '?') {
      const [first = '', last] = range.split('-');
      from = value(first);
      // `5/10` counts from 5 to the end of the field.
      if (last === undefined) to = stepText === undefined ? from : most;
      else to = value(last);
    }
    if (from === undefined || to === undefined || from > to) return undefined;
    for (let one = from; one <= to; one += step) values.add(one);
  }
  return [...values].sort((a, b) => a - b);
}

export function parseCron(expression: string): Cron | undefined {
  const fields = expression.trim().split(/\s+/);
  if (fields.length !== 6 && fields.length !== 7) return undefined;

  const [second = '', minute = '', hour = '', day = '', month = ''] = fields;
  const seconds = readField(second, 0, 59);
  const minutes = readField(minute, 0, 59);
  const hours = readField(hour, 0, 23);
  const days = readField(day, 1, 31);
  const months = readField(month, 1, 12, MONTHS);
  const weekdays = readField(fields[5] ?? '', 1, 7, WEEKDAYS);
  const years = readField(fields[6] ?? '*', 1970, 2100);
  if (!seconds || !minutes || !hours || !days || !months || !weekdays || !years)
    return undefined;

  return {
    seconds,
    minutes,
    hours,
    days: new Set(days),
    months: new Set(months),
    weekdays: new Set(weekdays),
    years: (fields[6] ?? '*') === '*' ? undefined : new Set(years),
  };
}

function matchesDay(cron: Cron, day: Day): boolean {
  const [year = 0, month = 0, date = 0] = day.split('-').map(Number);
  return (
    cron.days.has(date) &&
    cron.months.has(month) &&
    cron.weekdays.has(weekday(day) + 1) &&
    (cron.years?.has(year) ?? true)
  );
}

/** How often it fires on a day it fires on. */
export function firingsPerDay(cron: Cron): number {
  return cron.seconds.length * cron.minutes.length * cron.hours.length;
}

/** How often it fires on `day` of its own zone. */
export function firingsOn(cron: Cron, day: Day): number {
  return matchesDay(cron, day) ? firingsPerDay(cron) : 0;
}

/** Every firing from `from` until `to`, by the clock of `zone`. Only for one
 *  that fires a few times a day. */
export function firingsBetween(
  cron: Cron,
  zone: string,
  from: number,
  to: number
): number[] {
  const found: number[] = [];
  const last = dayOf(to - 1, zone);
  for (let day = dayOf(from, zone); day <= last; day = addDays(day, 1)) {
    if (!matchesDay(cron, day)) continue;
    for (const hour of cron.hours)
      for (const minute of cron.minutes)
        for (const second of cron.seconds) {
          const at = instantOn(day, zone, hour, minute, second);
          if (at !== undefined && at >= from && at < to) found.push(at);
        }
  }
  return found;
}
