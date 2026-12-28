import { formatLocale, t } from '@app/lib/i18n';
import { isSameDay } from 'date-fns';
import { match, P } from 'ts-pattern';
import {
  type BriefEventTime,
  type BriefReason,
  eventInstant,
} from '../core/brief';

const format = (time: number, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(formatLocale(), options).format(time);

const clock = (time: number) =>
  format(time, { hour: '2-digit', minute: '2-digit' });

function meetingTime(event: BriefEventTime, now: Date): string {
  const start = eventInstant(event.start, event.allDay);
  if (event.allDay) return t('dailyBrief.allDay');
  const time = clock(start);
  return start <= now.getTime()
    ? t('dailyBrief.meetingNow', {
        time: clock(eventInstant(event.end, false)),
      })
    : time;
}

function invitationTime(event: BriefEventTime, now: Date): string {
  const start = eventInstant(event.start, event.allDay);
  if (isSameDay(start, now)) return meetingTime(event, now);
  return format(start, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    ...(!event.allDay && ({ hour: '2-digit', minute: '2-digit' } as const)),
  });
}

/** Why the item is here, in the person's words. */
export function reasonText(reason: BriefReason, now: Date): string {
  return match(reason)
    .with({ kind: 'overdue' }, ({ days }) =>
      t('dailyBrief.overdue', { count: days })
    )
    .with({ kind: 'due_today' }, () => t('dailyBrief.dueToday'))
    .with({ kind: 'due_soon' }, ({ dueAt }) =>
      t('dailyBrief.dueOn', {
        date: format(Date.parse(dueAt), { day: 'numeric', month: 'long' }),
      })
    )
    .with({ kind: 'invitation' }, (event) =>
      t('dailyBrief.invitation', { time: invitationTime(event, now) })
    )
    .with({ kind: 'meeting' }, (event) => meetingTime(event, now))
    .with({ kind: 'reply' }, () => t('dailyBrief.reply'))
    .with({ kind: 'follow_up' }, () => t('dailyBrief.followUp'))
    .with({ kind: 'important' }, () => t('dailyBrief.important'))
    .with({ kind: 'mention' }, () => t('dailyBrief.mention'))
    .with({ kind: 'direct_message' }, () => t('dailyBrief.directMessage'))
    .with({ kind: 'unread' }, () => t('dailyBrief.unread'))
    .with({ kind: 'thread' }, () => t('dailyBrief.thread'))
    .with({ kind: 'agent_waiting' }, () => t('dailyBrief.agentWaiting'))
    .with({ kind: 'agent_failed' }, () => t('dailyBrief.agentFailed'))
    .with({ kind: 'agent_working' }, () => t('dailyBrief.agentWorking'))
    .with({ kind: 'agent_finished' }, () => t('dailyBrief.agentFinished'))
    .with({ kind: 'review' }, () => t('dailyBrief.review'))
    .with({ kind: 'missed_call' }, () => t('dailyBrief.missedCall'))
    .with({ kind: P.union('call_ended', 'updated') }, ({ kind }) =>
      t(kind === 'updated' ? 'dailyBrief.updated' : 'dailyBrief.callEnded')
    )
    .exhaustive();
}
