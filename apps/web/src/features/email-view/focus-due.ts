import { formatLocale, t } from '@app/lib/i18n';
import { parseLocalDate } from '@core/util/local-date';
import { differenceInCalendarDays, isSameYear } from 'date-fns';

type EmailFocusDue = {
  label: string;
  /** The full date, for the tooltip. */
  title: string;
  overdue: boolean;
};

/** A weekday names one day only within the week ahead. */
const DAYS_AS_WEEKDAY = 7;

function daysAhead(due: Date, now: Date): number {
  return differenceInCalendarDays(due, now);
}

function dueLabel(due: Date, now: Date): string {
  const days = daysAhead(due, now);
  if (days === 0) return t('mailView.dueToday');
  if (days === 1) return t('mailView.dueTomorrow');
  const date = due.toLocaleDateString(
    formatLocale(),
    days < DAYS_AS_WEEKDAY
      ? { weekday: 'short' }
      : {
          month: 'short',
          day: 'numeric',
          year: isSameYear(due, now) ? undefined : 'numeric',
        }
  );
  return t('mailView.dueOn', { date });
}

/**
 * How a Focus row shows the day its mail says it is due, against the viewer's
 * local today. `dueOn` is a calendar date, not an instant: `new Date(dueOn)` reads
 * it as midnight UTC, the day before anywhere west of Greenwich. A value this
 * build can't read shows nothing, since the server ships separately.
 */
export function emailFocusDue(
  dueOn: string,
  now: Date
): EmailFocusDue | undefined {
  const due = parseLocalDate(dueOn);
  if (!due) return undefined;

  const fullDate = due.toLocaleDateString(formatLocale(), {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
    year: 'numeric',
  });
  if (daysAhead(due, now) < 0) {
    return {
      label: t('mailView.overdue'),
      title: t('mailView.wasDueOn', { date: fullDate }),
      overdue: true,
    };
  }

  return {
    label: dueLabel(due, now),
    title: t('mailView.dueOn', { date: fullDate }),
    overdue: false,
  };
}
