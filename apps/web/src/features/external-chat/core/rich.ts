import { formatLocale, t } from '@app/lib/i18n';
import { match, P } from 'ts-pattern';

/** Someone WhatsApp named; `userId` when they are a verified Macro user. */
export type Person = { name: string; userId?: string };

/** `@<token>` in a body stands for this person. */
export type Mention = Person & { token: string };

type SystemAction =
  | 'group_created'
  | 'participants_added'
  | 'participants_removed'
  | 'participants_left'
  | 'participants_joined'
  | 'participants_promoted'
  | 'participants_demoted'
  | 'subject_changed'
  | 'icon_changed'
  | 'description_changed'
  | 'disappearing_changed'
  | 'message_pinned'
  | 'message_unpinned'
  | 'call';

type CallSummary = {
  video: boolean;
  outcome: 'answered' | 'missed' | 'rejected' | 'other';
  durationSeconds?: number;
};

/** A group event WhatsApp shows as a centered line, not a message. */
export type SystemLine = {
  type: 'system';
  action: SystemAction;
  actor?: Person;
  participants: Person[];
  value?: string;
  call?: CallSummary;
};

export type Poll = {
  type: 'poll';
  question: string;
  options: { name: string; votes: number; mine: boolean; voters: Person[] }[];
  /** 0: any number of options; 1: a single choice. */
  selectableCount: number;
  /** People who voted at all. */
  voters: number;
};

export type Location = {
  type: 'location';
  latitude: number;
  longitude: number;
  name?: string;
  address?: string;
  /** A link the sender attached. */
  url?: string;
  /** Live location: where it started. */
  live: boolean;
  comment?: string;
};

export type Contacts = {
  type: 'contacts';
  contacts: { name: string; phones: string[] }[];
};

export type ChatEvent = {
  type: 'event';
  name: string;
  description?: string;
  startAt?: string;
  endAt?: string;
  location?: string;
  joinLink?: string;
  canceled: boolean;
};

export type RichContent = SystemLine | Poll | Location | Contacts | ChatEvent;

/** A short label for a quoted or replied-to rich message. */
export function richPreview(rich: RichContent): string {
  return match(rich)
    .with({ type: 'system' }, () => t('externalConversation.systemUpdate'))
    .with({ type: 'poll' }, ({ question }) =>
      t('externalConversation.pollNamed', { question })
    )
    .with(
      { type: 'location' },
      ({ name, live }) =>
        name ??
        (live
          ? t('externalConversation.liveLocation')
          : t('externalConversation.location'))
    )
    .with({ type: 'contacts' }, ({ contacts }) =>
      contacts.length === 1
        ? t('externalConversation.contactNamed', {
            name: contacts[0]?.name ?? '',
          })
        : t('externalConversation.contactCount', { count: contacts.length })
    )
    .with({ type: 'event' }, ({ name }) =>
      t('externalConversation.eventNamed', { name })
    )
    .exhaustive();
}

/**
 * A sender-supplied link, kept only when it is an http(s) URL: anything else
 * (`javascript:`, `file:`, app schemes) would run or open in the app.
 */
export function webLink(value: string | null | undefined): string | undefined {
  if (!value) return undefined;
  try {
    const url = new URL(value);
    return url.protocol === 'http:' || url.protocol === 'https:'
      ? url.href
      : undefined;
  } catch {
    return undefined;
  }
}

/**
 * A maps link built here from the coordinates, never one the sender
 * supplied; nothing is fetched to render it.
 */
export function mapsUrl(location: Location): string {
  const query = `${location.latitude},${location.longitude}`;
  return `https://www.google.com/maps/search/?api=1&query=${encodeURIComponent(query)}`;
}

/** Coordinates as people read them: `40.7128° N, 74.0060° W`. */
export function formatCoordinates(location: Location): string {
  const latitude = t(
    location.latitude < 0
      ? 'externalConversation.south'
      : 'externalConversation.north',
    { degrees: Math.abs(location.latitude).toFixed(4) }
  );
  const longitude = t(
    location.longitude < 0
      ? 'externalConversation.west'
      : 'externalConversation.east',
    { degrees: Math.abs(location.longitude).toFixed(4) }
  );
  return `${latitude}, ${longitude}`;
}

/** `0:42`, `12:05`, `1:02:03`. */
export function formatDuration(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = String(seconds % 60).padStart(2, '0');
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}`
    : `${minutes}:${rest}`;
}

/** WhatsApp's own disappearing-message timer names: "24 hours", "7 days". */
export function disappearingLabel(
  value: string | undefined
): string | undefined {
  const seconds = Number(value ?? '0');
  if (!Number.isFinite(seconds) || seconds <= 0) return undefined;
  const days = seconds / 86400;
  if (Number.isInteger(days))
    return days === 1
      ? t('externalConversation.timerHours', { count: 24 })
      : t('externalConversation.timerDays', { count: days });
  const hours = seconds / 3600;
  if (Number.isInteger(hours))
    return t('externalConversation.timerHours', { count: hours });
  return t('externalConversation.timerMinutes', {
    count: Math.round(seconds / 60),
  });
}

/** "Ben", "Ben and Cy", "Ben, Cy and 2 others". */
export function namesList(people: Person[]): string {
  const names = people.map((person) => person.name);
  if (names.length === 0) return t('externalConversation.someone');
  if (names.length === 1) return names[0] ?? '';
  if (names.length <= 3)
    return t('externalConversation.namesAnd', {
      names: names.slice(0, -1).join(', '),
      last: names.at(-1) ?? '',
    });
  return t('externalConversation.namesMore', {
    names: names.slice(0, 2).join(', '),
    count: names.length - 2,
  });
}

/**
 * A system line in words, split like Chat's activity rows: who did it
 * (bold), what they did, and what it was done to (bold).
 */
export type SystemLineText = {
  actor?: string;
  verb: string;
  subject?: string;
  icon: 'added' | 'removed' | 'edit' | 'picture' | 'pin' | 'call' | 'timer';
};

/** `chat` decides whether a call reads as a group call. */
export function describeSystemLine(
  line: SystemLine,
  chat: 'group' | 'direct'
): SystemLineText {
  const text = systemLineParts(line, chat);
  // WhatsApp didn't say who: the verb starts the sentence.
  return text.actor
    ? text
    : {
        ...text,
        verb: `${text.verb.charAt(0).toUpperCase()}${text.verb.slice(1)}`,
      };
}

function systemLineParts(
  line: SystemLine,
  chat: 'group' | 'direct'
): SystemLineText {
  const actor = line.actor?.name;
  const people = namesList(line.participants);
  const single = line.participants.length <= 1;
  // Russian declines the unnamed person an admin acted on.
  const acted =
    line.participants.length > 0
      ? people
      : t('externalConversation.someoneAdded');
  return match(line)
    .returnType<SystemLineText>()
    .with({ action: 'group_created' }, ({ value }) =>
      value
        ? {
            actor,
            verb: t('externalConversation.groupCreated'),
            subject: t('externalConversation.quotedName', { name: value }),
            icon: 'added',
          }
        : { actor, verb: t('externalConversation.groupCreated'), icon: 'added' }
    )
    .with({ action: 'participants_added' }, () => ({
      actor,
      verb: t('externalConversation.added'),
      subject: acted,
      icon: 'added',
    }))
    .with({ action: 'participants_removed' }, () => ({
      actor,
      verb: t('externalConversation.removed'),
      subject: acted,
      icon: 'removed',
    }))
    .with({ action: 'participants_left' }, () => ({
      actor: people,
      verb: single
        ? t('externalConversation.leftOne')
        : t('externalConversation.leftMany'),
      icon: 'removed',
    }))
    .with({ action: 'participants_joined' }, () => ({
      actor: people,
      verb: single
        ? t('externalConversation.joinedOne')
        : t('externalConversation.joinedMany'),
      icon: 'added',
    }))
    .with({ action: 'participants_promoted' }, () => ({
      actor,
      verb: t('externalConversation.promoted'),
      subject: single
        ? t('externalConversation.promotedOne', { people: acted })
        : t('externalConversation.promotedMany', { people: acted }),
      icon: 'edit',
    }))
    .with({ action: 'participants_demoted' }, () => ({
      actor,
      verb: t('externalConversation.demoted'),
      subject: single
        ? t('externalConversation.demotedOne', { people: acted })
        : t('externalConversation.demotedMany', { people: acted }),
      icon: 'edit',
    }))
    .with({ action: 'subject_changed' }, ({ value }) =>
      value
        ? {
            actor,
            verb: t('externalConversation.renamedTo'),
            subject: t('externalConversation.quotedName', { name: value }),
            icon: 'edit',
          }
        : { actor, verb: t('externalConversation.renamed'), icon: 'edit' }
    )
    .with({ action: 'icon_changed' }, () => ({
      actor,
      verb: t('externalConversation.iconChanged'),
      icon: 'picture',
    }))
    .with({ action: 'description_changed' }, ({ value }) => ({
      actor,
      verb: value
        ? t('externalConversation.descriptionChanged')
        : t('externalConversation.descriptionRemoved'),
      icon: 'edit',
    }))
    .with({ action: 'disappearing_changed' }, ({ value }) => {
      const timer = disappearingLabel(value);
      return timer
        ? {
            actor,
            verb: t('externalConversation.disappearingOn'),
            subject: `(${timer})`,
            icon: 'timer',
          }
        : {
            actor,
            verb: t('externalConversation.disappearingOff'),
            icon: 'timer',
          };
    })
    .with({ action: 'message_pinned' }, () => ({
      actor,
      verb: t('externalConversation.pinned'),
      icon: 'pin',
    }))
    .with({ action: 'message_unpinned' }, () => ({
      actor,
      verb: t('externalConversation.unpinned'),
      icon: 'pin',
    }))
    .with({ action: 'call' }, ({ call }) => ({
      verb: callLine(call, chat),
      icon: 'call',
    }))
    .exhaustive();
}

function callLine(
  call: CallSummary | undefined,
  chat: 'group' | 'direct'
): string {
  const kind = match([chat, call?.video ?? false] as const)
    .with(['group', true], () => t('externalConversation.groupVideoCall'))
    .with(['group', false], () => t('externalConversation.groupVoiceCall'))
    .with(['direct', true], () => t('externalConversation.videoCall'))
    .with(['direct', false], () => t('externalConversation.voiceCall'))
    .exhaustive();
  const plain = `${kind.charAt(0).toUpperCase()}${kind.slice(1)}`;
  return match(call?.outcome)
    .with('missed', () => t('externalConversation.callMissed', { kind }))
    .with('rejected', () => t('externalConversation.callDeclined', { kind }))
    .with('answered', () =>
      call?.durationSeconds
        ? `${plain} · ${formatDuration(call.durationSeconds)}`
        : plain
    )
    .with(P.union('other', undefined), () => plain)
    .exhaustive();
}

/** The line as one sentence, for tooltips and screen readers. */
export function systemLineSentence(text: SystemLineText): string {
  return [text.actor, text.verb, text.subject].filter(Boolean).join(' ');
}

const dayFormat = () =>
  new Intl.DateTimeFormat(formatLocale(), {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  });
const timeFormat = () =>
  new Intl.DateTimeFormat(formatLocale(), {
    hour: 'numeric',
    minute: '2-digit',
  });

/** "Fri, Oct 24, 2026 · 6:00 PM – 8:00 PM"; undefined without a start. */
export function eventWhen(event: ChatEvent): string | undefined {
  if (!event.startAt) return undefined;
  const start = new Date(event.startAt);
  if (Number.isNaN(start.getTime())) return undefined;
  const day = dayFormat();
  const time = timeFormat();
  const from = `${day.format(start)} · ${time.format(start)}`;
  const end = event.endAt ? new Date(event.endAt) : undefined;
  if (!end || Number.isNaN(end.getTime())) return from;
  return day.format(end) === day.format(start)
    ? `${from} – ${time.format(end)}`
    : `${from} – ${day.format(end)} · ${time.format(end)}`;
}
