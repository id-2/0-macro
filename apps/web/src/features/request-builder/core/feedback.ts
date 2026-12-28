import type { FoldedMessage } from '@service-agent-fold/generated/types';
import type { RequestPack } from './request-library';

export const HISTORY_LIMIT = 200;
export type Vote = 'helpful' | 'unhelpful';
export type LibraryDelivery = (receipt?: {
  sessionId: string;
  actionId: string;
  queued: boolean;
}) => void;

// Only the draft keeps parameter values. History records catalog IDs,
// never the filled fields, the request, or the answer.
export interface PickedCards {
  workflow: string;
  intent: string;
  cards: string[];
}
export interface LibrarySelection extends PickedCards {
  values: Record<string, string>;
}

export interface Sample extends PickedCards {
  attempt: string;
  sessionId?: string;
  actionId?: string;
  queued?: boolean;
  json?: boolean;
  validJson?: boolean;
  durationMs?: number;
  outcome:
    | 'sending'
    | 'rejected'
    | 'waiting'
    | 'completed'
    | 'interrupted'
    | 'discarded';
  vote?: Vote;
}
export interface Feedback {
  paused: boolean;
  rows: Sample[];
}

function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

function picked(
  value: Record<string, unknown>
): value is Record<string, unknown> & PickedCards {
  return (
    typeof value.workflow === 'string' &&
    /^W\d{3}$/.test(value.workflow) &&
    typeof value.intent === 'string' &&
    /^P\d{3}$/.test(value.intent) &&
    Array.isArray(value.cards) &&
    value.cards.length > 0 &&
    value.cards.length <= 5 &&
    value.cards.every(
      (id) => typeof id === 'string' && /^[PRCWM]\d{3}$/.test(id)
    ) &&
    new Set(value.cards.map((id) => id[0])).size === value.cards.length
  );
}

export function selection(value: unknown): LibrarySelection | undefined {
  if (!record(value) || !picked(value) || !record(value.values)) return;
  const values: Record<string, string> = {};
  for (const [key, field] of Object.entries(value.values)) {
    if (
      typeof field !== 'string' ||
      !/^[a-z]\w*$/i.test(key) ||
      key in Object.prototype
    )
      return;
    values[key] = field;
  }
  return {
    workflow: value.workflow,
    intent: value.intent,
    cards: value.cards,
    values,
  };
}

function sample(value: unknown): value is Sample {
  if (!record(value) || !picked(value) || typeof value.attempt !== 'string')
    return false;
  const outcome = value.outcome;
  if (
    outcome !== 'sending' &&
    outcome !== 'rejected' &&
    outcome !== 'waiting' &&
    outcome !== 'completed' &&
    outcome !== 'interrupted' &&
    outcome !== 'discarded'
  )
    return false;
  if (
    outcome !== 'sending' &&
    outcome !== 'rejected' &&
    (typeof value.sessionId !== 'string' || typeof value.actionId !== 'string')
  )
    return false;
  return (
    (value.vote === undefined ||
      (outcome === 'completed' &&
        (value.vote === 'helpful' || value.vote === 'unhelpful'))) &&
    (value.durationMs === undefined ||
      (typeof value.durationMs === 'number' &&
        Number.isFinite(value.durationMs) &&
        value.durationMs >= 0)) &&
    [value.json, value.queued, value.validJson].every(
      (v) => v === undefined || typeof v === 'boolean'
    )
  );
}

export function parseFeedback(raw: string | null): Feedback {
  try {
    const value: unknown = raw && JSON.parse(raw);
    if (record(value) && Array.isArray(value.rows)) {
      return {
        paused: value.paused === true,
        rows: value.rows.slice(-HISTORY_LIMIT).filter(sample),
      };
    }
  } catch {
    // Malformed local data must never prevent composing a message.
  }
  return { paused: false, rows: [] };
}

export function acknowledge(
  rows: Sample[],
  attempt: string,
  receipt: Parameters<LibraryDelivery>[0]
): Sample[] {
  const row = rows.find((item) => item.attempt === attempt);
  if (!row || (row.outcome !== 'sending' && row.outcome !== 'rejected'))
    return rows;
  if (
    receipt &&
    rows.some(
      (item) =>
        item.sessionId === receipt.sessionId &&
        item.actionId === receipt.actionId
    )
  )
    return rows.filter((item) => item !== row);
  return rows.map((item) =>
    item !== row
      ? item
      : {
          ...item,
          ...receipt,
          outcome: receipt ? 'waiting' : 'rejected',
        }
  );
}

export type Observation = Pick<
  FoldedMessage,
  | 'agentSessionId'
  | 'author'
  | 'requestId'
  | 'pending'
  | 'turn'
  | 'stop'
  | 'postedAt'
  | 'parts'
>;

function jsonAnswer(message: Observation): boolean {
  const text = message.parts
    .map((part) => (part.kind === 'text' ? part.text : ''))
    .join('');
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
}

// Same join as PromptTrace. The response has no requestId. Never pair
// by position, the latest active session, or the text of a queued prompt.
export function observeReplies(
  rows: Sample[],
  owner: string,
  session: string,
  messages: readonly Observation[]
) {
  const tracked = new Map(
    rows
      .filter(
        (row) =>
          row.sessionId === session &&
          row.actionId &&
          row.outcome !== 'discarded'
      )
      .map((row) => [row.actionId, row])
  );
  const ratings = new Map<number, Sample>();
  if (!tracked.size) return { rows, ratings };
  const byTurn = new Map<number, { row: Sample; sent: string | null }>();
  const answers = new Map<number, Observation>();
  for (const message of messages) {
    if (message.agentSessionId !== session || message.pending) continue;
    if (
      message.author.kind === 'user' &&
      message.requestId &&
      (!message.author.userId || message.author.userId === owner)
    ) {
      const row = tracked.get(message.requestId);
      if (row) byTurn.set(message.turn, { row, sent: message.postedAt });
    } else if (message.author.kind === 'agent' && message.stop) {
      answers.set(message.turn, message);
    }
  }
  const updates = new Map<Sample, Sample>();
  for (const [turn, { row, sent }] of byTurn) {
    const answer = answers.get(turn);
    if (!answer?.stop) continue;
    const completed = answer.stop.kind === 'end_turn';
    let current = row;
    if (row.outcome === 'waiting') {
      const ms =
        sent && answer.postedAt
          ? Date.parse(answer.postedAt) - Date.parse(sent)
          : NaN;
      current = { ...row, outcome: completed ? 'completed' : 'interrupted' };
      if (completed && Number.isFinite(ms) && ms >= 0) current.durationMs = ms;
      if (completed && row.json) current.validJson = jsonAnswer(answer);
      updates.set(row, current);
    }
    if (completed && current.outcome === 'completed')
      ratings.set(turn, current);
  }
  return {
    rows: updates.size ? rows.map((row) => updates.get(row) ?? row) : rows,
    ratings,
  };
}

export function summarize(rows: Sample[]) {
  const completed = rows.filter((row) => row.outcome === 'completed');
  const rated = completed.filter((row) => row.vote);
  const durations = completed.flatMap((row) =>
    row.durationMs === undefined ? [] : [row.durationMs]
  );
  const json = completed.filter((row) => row.validJson !== undefined);
  return {
    attempts: rows.length,
    accepted: rows.filter((row) => row.actionId).length,
    queued: rows.filter((row) => row.queued).length,
    rejected: rows.filter((row) => row.outcome === 'rejected').length,
    interrupted: rows.filter((row) => row.outcome === 'interrupted').length,
    discarded: rows.filter((row) => row.outcome === 'discarded').length,
    pending: rows.filter(
      (row) => row.outcome === 'sending' || row.outcome === 'waiting'
    ).length,
    completed: completed.length,
    helpful: rated.filter((row) => row.vote === 'helpful').length,
    rated: rated.length,
    timed: durations.length,
    meanMs: durations.length
      ? Math.round(durations.reduce((a, b) => a + b, 0) / durations.length)
      : undefined,
    json: json.length,
    valid: json.filter((row) => row.validJson).length,
  };
}

// Only promote positively reviewed choices for the same baseline intent.
// A changed vote replaces the earlier one. No bias from delivery or silence.
// Replay only eligible cards, never field values or omitted roles.
export function preferences(pack: RequestPack, rows: Sample[], draft: string) {
  const intent = pack.prompt[0].id;
  const workflow = pack.workflow[0].id;
  const scores = new Map<string, number>();
  for (const row of rows) {
    if (
      row.workflow !== workflow ||
      row.intent !== intent ||
      row.outcome !== 'completed' ||
      !row.vote
    )
      continue;
    for (const id of row.cards)
      scores.set(id, (scores.get(id) ?? 0) + (row.vote === 'helpful' ? 1 : -1));
  }
  const preferred = new Set<string>();
  if (!scores.size) return preferred;
  const explicit = new Set(
    draft
      .slice(0, 4096)
      .toUpperCase()
      .match(/\b[WPRCM]\d{3}\b/g) ?? []
  );
  for (const list of Object.values(pack)) {
    if (!list.length) continue;
    const baseline = list[0].id;
    // Explicit choices and the inspection vs write boundary take priority.
    if (
      (workflow === 'W007' && baseline.startsWith('P')) ||
      list.some((card) => explicit.has(card.id))
    )
      continue;
    let best = baseline;
    for (const card of list) {
      if ((scores.get(card.id) ?? 0) > Math.max(0, scores.get(best) ?? 0))
        best = card.id;
    }
    if (best !== baseline) preferred.add(best);
  }
  return preferred;
}
