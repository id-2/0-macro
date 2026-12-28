/**
 * Pure derivations over the folded transcript for session-level summaries —
 * what the side panel shows. Everything here is a plain function of
 * `FoldedMessage[]`; the Solid layer wraps calls in memos.
 */

import { t } from '@app/lib/i18n';
import type {
  FoldedMessage,
  MessagePart,
  PlanEntry,
} from '@service-agent-fold/generated/types';
import { diffLines } from 'diff';
import type { CountItem } from '../ui';

type ActivityLabel =
  | 'agentSession.filesEdited'
  | 'agentSession.filesRead'
  | 'agentSession.searches'
  | 'agentSession.commands'
  | 'agentSession.fetches';

/** Sum added/removed lines across file diffs for a +/− badge. */
export function countDiffChanges(
  diffs: { oldText?: string | null; newText: string }[]
) {
  let additions = 0;
  let deletions = 0;
  for (const diff of diffs) {
    for (const change of diffLines(diff.oldText ?? '', diff.newText)) {
      if (change.added) additions += change.count ?? 0;
      if (change.removed) deletions += change.count ?? 0;
    }
  }
  return { additions, deletions };
}

/**
 * The agent's current plan: the last `plan` part in the transcript. Plans are
 * carried whole each time, so later ones replace earlier ones.
 */
export function latestPlan(messages: FoldedMessage[]): PlanEntry[] | undefined {
  for (let m = messages.length - 1; m >= 0; m--) {
    const parts = messages[m]!.parts;
    for (let p = parts.length - 1; p >= 0; p--) {
      const part = parts[p]!;
      if (part.kind === 'plan') return part.entries;
    }
  }
  return undefined;
}

/**
 * How the latest run ended; undefined while one is going, and before the
 * first. It is not the session's status: a session whose last run failed is
 * still ready for another message.
 */
export function lastRunStop(messages: FoldedMessage[]) {
  const latest = messages.at(-1);
  // A prompt no reply follows yet has started the next run.
  if (latest?.author.kind === 'user') return undefined;
  return latest?.stop ?? undefined;
}

/**
 * Every tool call in the transcript, in order, descending into the calls a
 * subagent made: a file the subagent edited is a file the session edited.
 */
function* toolCalls(
  parts: readonly MessagePart[]
): Generator<Extract<MessagePart, { kind: 'tool_use' }>> {
  for (const part of parts) {
    if (part.kind !== 'tool_use') continue;
    yield part;
    if (part.detail.kind === 'subagent') {
      yield* toolCalls(part.detail.children);
    }
  }
}

/**
 * Tool-call counts by kind, shaped for `ui/CountSummary` ("3 files read,
 * 2 searches"). Zero-count items are included — the summary component slides
 * them in and out as counts move.
 */
export function activityCounts(messages: FoldedMessage[]): CountItem[] {
  const counts = { edit: 0, read: 0, search: 0, terminal: 0, fetch: 0 };
  for (const message of messages) {
    for (const part of toolCalls(message.parts)) {
      const kind = part.detail.kind;
      if (kind in counts) counts[kind as keyof typeof counts] += 1;
    }
  }
  // The label alone, in the form for one and for the count shown.
  const item = (key: keyof typeof counts, label: ActivityLabel): CountItem => ({
    key,
    count: counts[key],
    one: t(label, { count: 1 }),
    other: t(label, { count: counts[key] }),
  });
  return [
    item('edit', 'agentSession.filesEdited'),
    item('read', 'agentSession.filesRead'),
    item('search', 'agentSession.searches'),
    item('terminal', 'agentSession.commands'),
    item('fetch', 'agentSession.fetches'),
  ];
}
