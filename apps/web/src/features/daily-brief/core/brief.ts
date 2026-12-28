import {
  addDays,
  differenceInCalendarDays,
  isWeekend,
  startOfDay,
  subDays,
} from 'date-fns';

/** Where a brief's items come from. The ids are also stored in settings. */
export const BRIEF_SOURCE_IDS = [
  'tasks',
  'meetings',
  'mail',
  'channels',
  'external',
  'agents',
  'reviews',
  'calls',
  'documents',
  'projects',
  'crm',
] as const;

export type BriefSourceId = (typeof BRIEF_SOURCE_IDS)[number];

/** An ISO time each, or for a whole-day event a `YYYY-MM-DD` date. */
export type BriefEventTime = { start: string; end: string; allDay: boolean };

/** Why an item is in the brief. */
export type BriefReason =
  | { kind: 'overdue'; dueAt: string; days: number }
  | { kind: 'due_today'; dueAt: string }
  | { kind: 'due_soon'; dueAt: string }
  | ({ kind: 'invitation' } & BriefEventTime)
  | ({ kind: 'meeting' } & BriefEventTime)
  | { kind: 'reply' }
  | { kind: 'follow_up' }
  | { kind: 'important' }
  | { kind: 'mention' }
  | { kind: 'direct_message' }
  | { kind: 'unread' }
  | { kind: 'thread' }
  | { kind: 'agent_waiting' }
  | { kind: 'agent_failed' }
  | { kind: 'agent_working' }
  | { kind: 'agent_finished' }
  | { kind: 'review' }
  | { kind: 'missed_call' }
  | { kind: 'call_ended' }
  | { kind: 'updated' };

/**
 * The reasons that ask something of the person, most pressing first: the
 * order of the brief's next actions.
 */
const ACTION_ORDER = [
  'overdue',
  'due_today',
  'invitation',
  'agent_waiting',
  'reply',
  'mention',
  'direct_message',
  'review',
  'missed_call',
  'agent_failed',
  'follow_up',
] as const satisfies readonly BriefReason['kind'][];

const REST_ORDER = [
  'meeting',
  'due_soon',
  'unread',
  'thread',
  'important',
  'agent_working',
  'agent_finished',
  'call_ended',
  'updated',
] as const satisfies readonly BriefReason['kind'][];

const RANK = new Map<BriefReason['kind'], number>(
  [...ACTION_ORDER, ...REST_ORDER].map((kind, index) => [kind, index])
);

/** One row of the brief, which opens what it is about. */
export type BriefItem = {
  /** Unique within the brief. */
  id: string;
  source: BriefSourceId;
  title: string;
  /** Who or what it is from, where the title alone doesn't say. */
  from?: string;
  reason: BriefReason;
  /** When it last changed, as an ISO time. */
  at?: string;
  open: () => void;
};

/**
 * What a source has to say. `ready` with no items is an answer: there is
 * nothing. The other states never say that.
 */
export type BriefSourceStatus =
  | 'loading'
  | 'ready'
  | 'error'
  /** The person has not connected the account the source reads. */
  | 'not_connected'
  /** The server refused the person this source. */
  | 'no_access';

export type BriefSection = {
  source: BriefSourceId;
  status: BriefSourceStatus;
  items: readonly BriefItem[];
  /** The source has more than it was asked for. */
  hasMore: boolean;
  /** Being read, for the first time or again. */
  fetching: boolean;
  /** The items are the last ones read: refreshing them failed. */
  stale: boolean;
  retry: () => void;
};

export const needsAction = (item: Pick<BriefItem, 'reason'>): boolean =>
  ACTION_ORDER.some((kind) => kind === item.reason.kind);

/** An event's boundary as an instant; a whole day starts at local midnight. */
export const eventInstant = (value: string, allDay: boolean): number =>
  Date.parse(allDay ? `${value}T00:00:00` : value);

function reasonTime(reason: BriefReason): number | undefined {
  if ('dueAt' in reason) return Date.parse(reason.dueAt);
  if ('start' in reason) return eventInstant(reason.start, reason.allDay);
  return undefined;
}

/** What is scheduled comes soonest first, what happened latest first. */
function compareItems(first: BriefItem, second: BriefItem): number {
  const rank =
    (RANK.get(first.reason.kind) ?? 0) - (RANK.get(second.reason.kind) ?? 0);
  if (rank !== 0) return rank;

  const firstTime = reasonTime(first.reason);
  const secondTime = reasonTime(second.reason);
  if (firstTime !== undefined && secondTime !== undefined) {
    return firstTime - secondTime;
  }

  return Date.parse(second.at ?? '') - Date.parse(first.at ?? '') || 0;
}

export const sortItems = (items: readonly BriefItem[]): BriefItem[] =>
  [...items].sort(compareItems);

/** The most next actions a brief lists. */
export const MAX_ACTIONS = 5;
/** The most rows a source lists; the rest are behind its section's link. */
export const MAX_SECTION_ITEMS = 5;

export type BriefGroup = {
  source: BriefSourceId;
  items: readonly BriefItem[];
  /** How many more were read than are listed. */
  more: number;
  /** Even more were not read. */
  hasMore: boolean;
};

export type Brief = {
  /** Still waiting for the first answer of some source. */
  loading: boolean;
  /** How many items ask something of the person, listed or not. */
  actionCount: number;
  actions: readonly BriefItem[];
  /** The sources with something to show besides the listed actions. */
  groups: readonly BriefGroup[];
  /** The sources that answered just now that there is nothing. */
  quiet: readonly BriefSourceId[];
  /** The sources whose rows, if any, are the last ones read. */
  outdated: readonly BriefSection[];
  failed: readonly BriefSection[];
  notConnected: readonly BriefSourceId[];
  noAccess: readonly BriefSourceId[];
  /** Every connected source answered just now, so what is missing isn't there. */
  complete: boolean;
};

/**
 * The brief of the given sources. An item appears once: as a next action, or
 * under its source.
 */
export function composeBrief(sections: readonly BriefSection[]): Brief {
  const withStatus = (status: BriefSourceStatus) =>
    sections.filter((section) => section.status === status);
  const ready = withStatus('ready');

  const pressing = sortItems(
    ready.flatMap((section) => section.items.filter(needsAction))
  );
  const actions = pressing.slice(0, MAX_ACTIONS);
  const listed = new Set(actions.map((item) => item.id));

  const groups = ready.flatMap((section): BriefGroup[] => {
    const rest = sortItems(
      section.items.filter((item) => !listed.has(item.id))
    );
    if (rest.length === 0) return [];
    const { source, hasMore } = section;
    const items = rest.slice(0, MAX_SECTION_ITEMS);
    const more = rest.length - items.length;
    return [{ source, items, more, hasMore }];
  });

  const sources = (from: readonly BriefSection[]) =>
    from.map((section) => section.source);

  return {
    loading: sections.some((section) => section.status === 'loading'),
    actionCount: pressing.length,
    actions,
    groups,
    quiet: sources(
      ready.filter(({ items, stale }) => items.length === 0 && !stale)
    ),
    outdated: ready.filter(({ stale }) => stale),
    failed: withStatus('error'),
    notConnected: sources(withStatus('not_connected')),
    noAccess: sources(withStatus('no_access')),
    complete: sections.every(
      ({ status, stale }) =>
        status === 'not_connected' || (status === 'ready' && !stale)
    ),
  };
}

/**
 * The start of the last working day before `now`: what changed since then is
 * news. On a Monday that is Friday.
 */
export function newsSince(now: Date): Date {
  let day = subDays(startOfDay(now), 1);
  while (isWeekend(day)) day = subDays(day, 1);
  return day;
}

const isSince = (at: string | undefined, since: Date) =>
  at !== undefined && Date.parse(at) >= since.getTime();

/** The days, today included, whose unanswered invitations are listed. */
export const INVITATION_DAYS = 7;

/** Today's meetings that are not over, and the coming days' invitations. */
export function meetingReason(
  event: BriefEventTime & { awaitsAnswer: boolean },
  now: Date
): BriefReason | undefined {
  const { start, end, allDay, awaitsAnswer } = event;
  const today = startOfDay(now);
  const horizon = addDays(today, awaitsAnswer ? INVITATION_DAYS : 1);
  const isOver = eventInstant(end, allDay) <= now.getTime();
  if (isOver || eventInstant(start, allDay) >= horizon.getTime()) {
    return undefined;
  }
  return { kind: awaitsAnswer ? 'invitation' : 'meeting', start, end, allDay };
}

/** Days ahead a due date is worth a mention. */
const DUE_SOON_DAYS = 3;

export function taskReason(
  dueAt: string | undefined,
  now: Date
): BriefReason | undefined {
  if (!dueAt) return undefined;
  const days = differenceInCalendarDays(new Date(dueAt), now);
  if (Number.isNaN(days) || days > DUE_SOON_DAYS) return undefined;
  if (days < 0) return { kind: 'overdue', dueAt, days: -days };
  return { kind: days === 0 ? 'due_today' : 'due_soon', dueAt };
}

export function mailReason(mail: {
  needsReply: boolean;
  needsFollowUp: boolean;
  isRead: boolean;
}): BriefReason | undefined {
  if (mail.needsReply) return { kind: 'reply' };
  if (mail.needsFollowUp) return { kind: 'follow_up' };
  return mail.isRead ? undefined : { kind: 'important' };
}

/** The states of a channel's latest notifications, of a channel with news. */
type ChannelNews = {
  isDirect: boolean;
  /** The person's mentions, thread replies included. */
  mentions: readonly string[];
  /** Messages in the channel itself, thread replies left out. */
  messages: readonly string[];
};

export function channelReason({
  isDirect,
  mentions,
  messages,
}: ChannelNews): BriefReason | undefined {
  const isUnseen = (state: string) => state === 'unseen';
  if (mentions.some(isUnseen)) return { kind: 'mention' };
  if (messages.some(isUnseen)) {
    return { kind: isDirect ? 'direct_message' : 'unread' };
  }
  // No sign of a message means the news is in a thread. A sign that was seen
  // means the person has read the channel since the list was loaded.
  return mentions.length + messages.length === 0
    ? { kind: 'thread' }
    : undefined;
}

export function agentReason(
  session: {
    state: 'starting' | 'working' | 'waiting' | 'dormant';
    failed: boolean;
    updatedAt?: string;
  },
  since: Date
): BriefReason | undefined {
  if (session.state === 'waiting') return { kind: 'agent_waiting' };
  if (session.state === 'working' || session.state === 'starting') {
    return { kind: 'agent_working' };
  }
  if (!isSince(session.updatedAt, since)) return undefined;
  return { kind: session.failed ? 'agent_failed' : 'agent_finished' };
}

export function callReason(
  call: { missed: boolean; isActive: boolean; updatedAt?: string },
  since: Date
): BriefReason | undefined {
  if (call.isActive || !isSince(call.updatedAt, since)) return undefined;
  return { kind: call.missed ? 'missed_call' : 'call_ended' };
}

export const updatedReason = (
  updatedAt: string | undefined,
  since: Date
): BriefReason | undefined =>
  isSince(updatedAt, since) ? { kind: 'updated' } : undefined;
