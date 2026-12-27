import { interfaceLanguage } from '@app/lib/i18n';
import { formatLocale } from '@app/lib/i18n';
import type { DateValue } from '@core/util/date';
import {
  differenceInDays,
  differenceInHours,
  differenceInMilliseconds,
  differenceInMinutes,
  differenceInMonths,
  differenceInWeeks,
  differenceInYears,
  format,
  isSameYear,
  isToday,
  isYesterday,
  toDate,
} from 'date-fns';

/**
 * Formats a timestamp into a human-readable string in the interface locale.
 * - Today: Shows time (e.g., "2:30 PM")
 * - Same year: Shows month and day (e.g., "Jan 27")
 * - Older: Shows full date (e.g., "1/27/24")
 */
export function formatTimestamp(date: DateValue): string {
  const value = toDate(date);
  if (Number.isNaN(value.getTime())) return 'Invalid Date';
<<<<<<< HEAD
  const ru = interfaceLanguage() === 'ru';
  if (isToday(value)) {
    return ru ? format(value, 'HH:mm') : format(value, 'h:mm a');
  }
||||||| 969dd62ca1
  if (isToday(value)) {
    return format(value, 'h:mm a');
  }
=======
  // The cached formatters are pinned to UTC: shifting by the system offset
  // gives the local wall-clock time and follows system time-zone changes.
  const wallClock = new Date(
    value.getTime() - value.getTimezoneOffset() * 60_000
  );
  return timestampFormatter(formatLocale(), timestampKind(value)).format(
    wallClock
  );
}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

<<<<<<< HEAD
  if (isSameYear(value, new Date())) {
    return ru
      ? value.toLocaleDateString('ru-RU', { month: 'short', day: 'numeric' })
      : format(value, 'MMM d');
  }
||||||| 969dd62ca1
  if (isSameYear(value, new Date())) {
    return format(value, 'MMM d');
  }
=======
type TimestampKind = 'time' | 'monthDay' | 'date';
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b

<<<<<<< HEAD
  return ru ? format(value, 'dd.MM.yy') : format(value, 'M/d/yy');
||||||| 969dd62ca1
  return format(value, 'M/d/yy');
=======
const TIMESTAMP_FORMAT_OPTIONS: Record<
  TimestampKind,
  Intl.DateTimeFormatOptions
> = {
  time: { hour: 'numeric', minute: '2-digit' },
  monthDay: { month: 'short', day: 'numeric' },
  date: { year: '2-digit', month: 'numeric', day: 'numeric' },
};

const TIMESTAMP_FORMATTERS = new Map<string, Intl.DateTimeFormat>();

function timestampFormatter(
  locale: string,
  kind: TimestampKind
): Intl.DateTimeFormat {
  const key = `${locale}|${kind}`;
  let formatter = TIMESTAMP_FORMATTERS.get(key);
  if (!formatter) {
    formatter = new Intl.DateTimeFormat(locale, {
      ...TIMESTAMP_FORMAT_OPTIONS[kind],
      timeZone: 'UTC',
    });
    TIMESTAMP_FORMATTERS.set(key, formatter);
  }
  return formatter;
}

function timestampKind(value: Date): TimestampKind {
  if (isToday(value)) return 'time';
  if (isSameYear(value, new Date())) return 'monthDay';
  return 'date';
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
}

/**
 * Formats a timestamp into a relative human-readable string.
 * - Under 60 minutes: "X minutes ago"
 * - Under 24 hours: "X hours ago"
 * - Yesterday: "3:45pm yesterday"
 * - Older: Shows date (e.g., "Jan 27" or "1/27/24")
 */
export function formatRelativeTimestamp(
  date: DateValue,
  options?: { condensed?: boolean }
): string {
  const now = new Date();
  const condensed = options?.condensed ?? false;
  const ru = interfaceLanguage() === 'ru';

  const minutesAgo = differenceInMinutes(now, date);

  if (minutesAgo < 1) {
    return ru ? 'только что' : 'just now';
  }

  if (minutesAgo < 60) {
    if (ru) return `${minutesAgo} мин назад`;
    const unit = condensed ? 'min' : minutesAgo === 1 ? 'minute' : 'minutes';
    return `${minutesAgo} ${unit} ago`;
  }

  const hoursAgo = differenceInHours(now, date);

  if (hoursAgo < 24) {
    if (ru) return `${hoursAgo} ч назад`;
    const unit = condensed ? 'hr' : hoursAgo === 1 ? 'hour' : 'hours';
    return `${hoursAgo} ${unit} ago`;
  }

  if (isYesterday(date)) {
    if (ru) return condensed ? 'вчера' : `${format(date, 'HH:mm')} вчера`;
    return condensed ? 'yest' : `${format(date, 'h:mma')} yesterday`;
  }

  if (isSameYear(date, now)) {
    return format(date, 'MMM d');
  }

  return ru ? format(date, 'dd.MM.yy') : format(date, 'M/d/yy');
}

/**
 * The shortest relative age for dense rows: `now`, `5m`, `17h`, `8d`, `3w`,
 * `1mo`, `2y`. An unparseable value is returned as is.
 */
export function formatCompactRelativeTimestamp(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;

  const ru = interfaceLanguage() === 'ru';
  const now = new Date();
  const ageMs = Math.max(0, differenceInMilliseconds(now, date));
  const seconds = Math.floor(ageMs / 1000);
  if (seconds < 60) return ru ? 'сейчас' : 'now';

  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return ru ? `${minutes} мин` : `${minutes}m`;

  const hours = Math.floor(minutes / 60);
  if (hours < 24) return ru ? `${hours} ч` : `${hours}h`;

  const days = differenceInDays(now, date);
  if (days < 7) return ru ? `${Math.max(1, days)} д` : `${Math.max(1, days)}d`;

  const weeks = differenceInWeeks(now, date);
  if (weeks < 5)
    return ru ? `${Math.max(1, weeks)} нед` : `${Math.max(1, weeks)}w`;

  const months = differenceInMonths(now, date);
  if (months < 12)
    return ru ? `${Math.max(1, months)} мес` : `${Math.max(1, months)}mo`;

  const years = Math.max(1, differenceInYears(now, date));
  return ru ? `${years} г` : `${years}y`;
}

/**
 * Formats a date + time in a single concise line, e.g. "Apr 15, 2:30 PM" or
 * "1/27/24, 2:30 PM". Used when a row needs both pieces (e.g. routine
 * next-run times).
 */
export function formatDateAndTime(date: DateValue): string {
  const d = typeof date === 'string' ? new Date(date) : date;
  const dateLabel = isSameYear(d, new Date())
    ? format(d, 'MMM d')
    : format(d, 'M/d/yy');
  const timeLabel = format(d, 'h:mm a');
  return `${dateLabel}, ${timeLabel}`;
}
