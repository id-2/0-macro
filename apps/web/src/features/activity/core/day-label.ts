import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import { addDays, format } from 'date-fns';
import {
  formatOverviewDate,
  OVERVIEW_TZ,
  parseOverviewDate,
} from './activity-dates';
import type { ActivityOverview } from './event';

/** One day of the overview in words, with its weekday. */
export function dayLabel(date: string): string {
  if (interfaceLanguage() === 'en') {
    return format(parseOverviewDate(date), 'EEE, MMM d, yyyy', {
      in: OVERVIEW_TZ,
    });
  }
  return new Intl.DateTimeFormat(formatLocale(), {
    timeZone: 'UTC',
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  }).format(parseOverviewDate(date));
}

function shortDate(date: string): string {
  return new Intl.DateTimeFormat(formatLocale(), {
    timeZone: 'UTC',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  }).format(parseOverviewDate(date));
}

/** The first and last day the overview covers; its `to` is the day after. */
export function periodLabel(
  overview: Pick<ActivityOverview, 'from' | 'to'>
): string {
  const last = formatOverviewDate(addDays(parseOverviewDate(overview.to), -1));
  return t('activity.period', {
    from: shortDate(overview.from),
    to: shortDate(last),
  });
}

/** The date `offset` days from `from` within `days`, stopping at the ends. */
export function stepDay(
  days: readonly { date: string }[],
  from: string | undefined,
  offset: number
): string | undefined {
  const index = days.findIndex((day) => day.date === from);
  if (index === -1) return days.at(-1)?.date;
  const next = Math.min(days.length - 1, Math.max(0, index + offset));
  return days[next]?.date;
}
