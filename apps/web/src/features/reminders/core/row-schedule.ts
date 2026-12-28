import { t } from '@app/lib/i18n';
import type { EmailFollowup } from '@service-storage/generated/schemas/emailFollowup';
import { formatReminderOccurrence } from './schedule-instant';

/** Describe the email snooze's schedule and inbox restoration state. */
export function emailReminderScheduleLabel(
  followup: EmailFollowup,
  now: number,
  viewerTimezone = Intl.DateTimeFormat().resolvedOptions().timeZone
): string {
  const instant = formatReminderOccurrence(
    followup.remindAt,
    viewerTimezone,
    viewerTimezone
  );
  if (!instant) return t('emailReminder.unavailable');
  const status = {
    archiving: t('emailReminder.schedulingReturn'),
    pending:
      new Date(followup.remindAt).getTime() <= now
        ? t('emailReminder.due')
        : t('emailReminder.returning'),
    returning: t('emailReminder.returningInbox'),
    returned: t('emailReminder.returned'),
    cancelled: t('emailReminder.cancelled'),
    removed: t('emailReminder.removed'),
  }[followup.state];
  const conditional =
    followup.condition === 'if_no_reply' &&
    (followup.state === 'pending' || followup.state === 'archiving');
  return conditional
    ? t('emailReminder.rowIfNoReply', { status, date: instant })
    : `${status}: ${instant}`;
}
