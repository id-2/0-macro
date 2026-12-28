import type { ActionType } from './permissions';

/** What to say of an action besides its type and whom it reaches. */
export type ActionDetails = {
  /** What it does, when that is narrower than its type. */
  special?: string;
  /** The connected app's tool it uses, whose arguments are the app's own. */
  tool?: string;
  /** What it is about, such as an email's subject. */
  subject?: string;
};

/** Something the bot asked its owner to approve. */
export type ActionRequest = {
  id: string;
  sessionId: string;
  /** Absent for an action of no known type. */
  actionType?: ActionType | null;
  /** One line saying what it does. */
  summary: string;
  details?: ActionDetails;
  recipients: string[];
  /** The websites it opens, once told apart from whom it reaches. */
  sites?: string[];
  /** Exactly what would be done. */
  content: Record<string, unknown>;
  status: string;
  createdAt: string;
  expiresAt: string;
};

/** What the bot did outside its owner's workspace. */
export type ExternalAction = {
  id: string;
  sessionId: string;
  summary: string;
  outcome: 'executed' | 'draft';
  /** The standing permission that allowed it. */
  grantId?: string | null;
  /** The owner's approval that allowed it. */
  requestId?: string | null;
  createdAt: string;
};

export type WorkState = 'waiting' | 'running' | 'finished' | 'failed';

/** One conversation or automation run of the bot. */
export type WorkSession = {
  id: string;
  title: string;
  state: WorkState;
  /** Whether an automation started it. */
  scheduled: boolean;
  updatedAt: string;
};

export type WorkItem = WorkSession & { actions: ExternalAction[] };

/** One step of a piece of work, in the words of its session. */
export type WorkStep = {
  id: string;
  label: string;
  status: 'running' | 'completed' | 'failed' | 'interrupted';
};

export type Work = {
  waiting: WorkItem[];
  running: WorkItem[];
  finished: WorkItem[];
};

/**
 * The bot's work: what waits for the owner, what it is doing and what it
 * finished, newest first. A session whose request is shown for an answer isn't
 * listed as waiting too, nor as finished: a run that asked goes on once it is
 * answered. An action from a session that isn't listed
 * stands for it, so nothing the bot sent goes missing.
 */
export function groupWork(input: {
  sessions: readonly WorkSession[];
  requests: readonly ActionRequest[];
  actions: readonly ExternalAction[];
}): Work {
  const actionsBySession = new Map<string, ExternalAction[]>();
  for (const action of input.actions) {
    const known = actionsBySession.get(action.sessionId);
    if (known) known.push(action);
    else actionsBySession.set(action.sessionId, [action]);
  }

  const listed = new Set(input.sessions.map((session) => session.id));
  const items: WorkItem[] = input.sessions.map((session) => ({
    ...session,
    actions: actionsBySession.get(session.id) ?? [],
  }));
  for (const [id, actions] of actionsBySession) {
    const latest = actions.reduce<ExternalAction | undefined>(
      (last, action) =>
        !last || Date.parse(action.createdAt) > Date.parse(last.createdAt)
          ? action
          : last,
      undefined
    );
    if (listed.has(id) || !latest) continue;
    items.push({
      id,
      title: latest.summary,
      state: 'finished',
      scheduled: false,
      updatedAt: latest.createdAt,
      actions,
    });
  }
  items.sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));

  const asking = new Set(input.requests.map((request) => request.sessionId));
  const settled = items.filter((item) => !asking.has(item.id));
  return {
    waiting: settled.filter((item) => item.state === 'waiting'),
    running: settled.filter((item) => item.state === 'running'),
    finished: settled.filter(
      (item) => item.state === 'finished' || item.state === 'failed'
    ),
  };
}

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;

/** How long a request can still be answered; nothing once it ran out. */
export function timeLeft(
  expiresAt: string,
  now: number
): { value: number; unit: 'hour' | 'minute' } | undefined {
  const left = Date.parse(expiresAt) - now;
  if (!(left > 0)) return undefined;
  if (left >= HOUR_MS)
    return { value: Math.floor(left / HOUR_MS), unit: 'hour' };
  return { value: Math.max(1, Math.floor(left / MINUTE_MS)), unit: 'minute' };
}

const CHANNEL_RECIPIENT = 'channel:';

/** The channel a recipient stands for; undefined for anything else. */
export function channelIdOf(recipient: string): string | undefined {
  return recipient.startsWith(CHANNEL_RECIPIENT)
    ? recipient.slice(CHANNEL_RECIPIENT.length)
    : undefined;
}

const SITE_RECIPIENT = 'web:';

/** Whom an action reaches, by name, and which websites it opens: the server
 *  keeps both in one list. */
export function reachOf(
  recipients: readonly string[],
  name: (recipient: string) => string
): { recipients: string[]; sites: string[] } {
  const isSite = (recipient: string) => recipient.startsWith(SITE_RECIPIENT);
  return {
    recipients: recipients.filter((one) => !isSite(one)).map(name),
    sites: recipients
      .filter(isSite)
      .map((site) => site.slice(SITE_RECIPIENT.length)),
  };
}

/**
 * A request as its owner reads it: whom it reaches by name, and the ids of
 * those channels in its content by name too. A channel without a known name
 * keeps its id in the content, which is all there is to tell it by.
 */
export function withNames(
  request: ActionRequest,
  names: {
    recipient(recipient: string): string;
    channel(id: string): string | undefined;
  }
): ActionRequest {
  const channelNames = new Map(
    request.recipients.flatMap((recipient) => {
      const id = channelIdOf(recipient);
      const name = id === undefined ? undefined : names.channel(id);
      return id !== undefined && name ? [[id, name] as const] : [];
    })
  );
  const named = (value: unknown): unknown => {
    if (typeof value === 'string')
      return channelNames.get(value.toLowerCase()) ?? value;
    if (Array.isArray(value)) return value.map(named);
    return isRecord(value) ? namedRecord(value) : value;
  };
  const namedRecord = (record: Record<string, unknown>) =>
    Object.fromEntries(
      Object.entries(record).map(([key, value]) => [key, named(value)])
    );
  return {
    ...request,
    ...reachOf(request.recipients, names.recipient),
    content: namedRecord(request.content),
  };
}

/** Whether `content` is a request the bot's code sent to Rox, rather than the
 *  arguments of a tool. */
export function isRoxRequest(content: Record<string, unknown>): boolean {
  return typeof content.method === 'string' && typeof content.path === 'string';
}

export type ContentRow = {
  /** The field's name, after those of the fields it is in. */
  path: string[];
  text: string;
};

/**
 * All of an action's content, one row per field, so the owner approves what
 * they read. A field in a nested object takes a row of its own; a list of
 * plain values takes a line per value, and any other list stays JSON.
 */
export function contentRows(
  content: Record<string, unknown>,
  parents: readonly string[] = []
): ContentRow[] {
  return Object.entries(content).flatMap(([key, value]) => {
    const path = [...parents, key];
    if (isRecord(value) && Object.keys(value).length > 0)
      return contentRows(value, path);
    return [{ path, text: valueText(value) }];
  });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function valueText(value: unknown): string {
  if (typeof value === 'string') return value;
  if (
    Array.isArray(value) &&
    value.length > 0 &&
    value.every((item) => typeof item !== 'object')
  )
    return value.map(String).join('\n');
  return JSON.stringify(value, null, 2) ?? '';
}
