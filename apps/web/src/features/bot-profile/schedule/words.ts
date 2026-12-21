import type { RoutineEventName } from '@app/features/routines/core/routine-triggers';
import { formatLocale, t } from '@app/lib/i18n';
import type { AutomationTrigger, DayRuns, Overlap } from './automations';
import { type Day, dayBounds } from './days';

/** What each event is called where the interface language matters. */
const EVENT_KEYS = {
  'document.created': 'botSchedule.event_document_created',
  'document.updated': 'botSchedule.event_document_updated',
  'document.deleted': 'botSchedule.event_document_deleted',
  'task.created': 'botSchedule.event_task_created',
  'task.status_changed': 'botSchedule.event_task_status_changed',
  'task.priority_changed': 'botSchedule.event_task_priority_changed',
  'task.property_changed': 'botSchedule.event_task_property_changed',
  'task.due': 'botSchedule.event_task_due',
  'task.starting': 'botSchedule.event_task_starting',
  'email.message_received': 'botSchedule.event_email_message_received',
  'email.labeled': 'botSchedule.event_email_labeled',
  'channel.created': 'botSchedule.event_channel_created',
  'channel.message_posted': 'botSchedule.event_channel_message_posted',
  'channel.mentioned': 'botSchedule.event_channel_mentioned',
  'channel.message_patched': 'botSchedule.event_channel_message_patched',
  'channel.message_attachment_created':
    'botSchedule.event_channel_message_attachment_created',
  'call.started': 'botSchedule.event_call_started',
  'call.ended': 'botSchedule.event_call_ended',
  github: 'botSchedule.event_github',
} as const satisfies Record<RoutineEventName, string>;

/** An event this build doesn't know keeps the name the server gave it. */
export function eventName(event: RoutineEventName): string {
  const key = EVENT_KEYS[event];
  return key ? t(key) : event;
}

/** Everything an automation waits for, each event once. */
export function eventNames(triggers: readonly AutomationTrigger[]): string {
  const events = triggers.flatMap((trigger) =>
    trigger.kind === 'event' ? trigger.events : []
  );
  return [...new Set(events)].map(eventName).join(', ');
}

/** Says that another bot's automation runs on the same event. */
export function overlapInWords({ automation, other, event }: Overlap): string {
  const names = {
    name: automation.name,
    other: other.name,
    event: eventName(event),
  };
  return other.botName
    ? t('botSchedule.overlap', { ...names, bot: other.botName })
    : t('botSchedule.overlapUnnamed', names);
}

export function clock(instant: number, zone: string): string {
  return new Intl.DateTimeFormat(formatLocale(), {
    timeZone: zone,
    hour: 'numeric',
    minute: '2-digit',
  }).format(instant);
}

/** All the times of a day's runs, or how many when there are too many. */
export function timesInWords(runs: DayRuns, zone: string): string {
  if (runs.times.length > 0)
    return runs.times.map((at) => clock(at, zone)).join(', ');
  return t('botSchedule.many', {
    total: runs.count,
    from: clock(runs.from, zone),
    to: clock(runs.to, zone),
  });
}

/** One run's time, or how many runs there are. */
export function timesInShort(runs: DayRuns, zone: string): string {
  return runs.count === 1
    ? clock(runs.from, zone)
    : t('botSchedule.times', { total: runs.count });
}

function formatDays(
  zone: string,
  options: Intl.DateTimeFormatOptions
): Intl.DateTimeFormat {
  return new Intl.DateTimeFormat(formatLocale(), {
    timeZone: zone,
    ...options,
  });
}

export function dayInWords(day: Day, zone: string): string {
  return formatDays(zone, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
  }).format(dayBounds(day, zone).from);
}

export function dayInShort(day: Day, zone: string): string {
  return formatDays(zone, { weekday: 'short', day: 'numeric' }).format(
    dayBounds(day, zone).from
  );
}

/** Enough within one week, whose dates stand above. */
export function weekdayInShort(day: Day, zone: string): string {
  return formatDays(zone, { weekday: 'short' }).format(
    dayBounds(day, zone).from
  );
}

export function daysInWords(first: Day, last: Day, zone: string): string {
  return formatDays(zone, { day: 'numeric', month: 'long' }).formatRange(
    dayBounds(first, zone).from,
    dayBounds(last, zone).from
  );
}
