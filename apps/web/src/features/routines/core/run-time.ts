import { formatLocale, t } from '@app/lib/i18n';
import { differenceInCalendarDays, isSameYear } from 'date-fns';

/** When a run started, as lists show it: its time today, else its day. */
export function formatRunTime(at: Date, now = new Date()): string {
  const daysAgo = differenceInCalendarDays(now, at);
  if (daysAgo <= 0)
    return at.toLocaleTimeString(formatLocale(), {
      hour: 'numeric',
      minute: '2-digit',
    });
  if (daysAgo === 1) return t('routinesUi.yesterday');
  // Seven days back is the weekday today has, so it is named by its date.
  if (daysAgo < 7)
    return at.toLocaleDateString(formatLocale(), { weekday: 'long' });
  return at.toLocaleDateString(formatLocale(), {
    month: 'short',
    day: 'numeric',
    ...(isSameYear(at, now) ? {} : { year: 'numeric' }),
  });
}
