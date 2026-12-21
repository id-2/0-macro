// Per-activation live trace hub & cache storage for `rox.agent-traces`.
//
// Caches only numeric turn totals (`cache/<sessionId>`) — never prompts,
// arguments, or raw tool outputs. Disabling drops all listeners while keeping
// user preferences; `deletePackageData` removes both cache and preferences.

import type { Host, ProjectedJournalEntry } from '@rox-one/extension-sdk';
import { sessionTotals } from './insights';
import {
  buildTurnsFromFrames,
  type JournalFrame,
  type SpanKind,
  type SpanStatus,
  type Turn,
} from './trace';

export interface CachedSessionTotals {
  readonly sessionId: string;
  readonly turns: number;
  readonly activeMs: number;
  readonly toolCalls: number;
  readonly subagents: number;
  readonly errors: number;
  readonly updatedAt: string;
}

type TraceListener = (sessionId: string) => void;

let listeners: Set<TraceListener> | undefined;
const inMemoryTurns = new Map<string, Turn[]>();

export function openTraceHub(): void {
  listeners = new Set<TraceListener>();
}

export function closeTraceHub(): void {
  listeners?.clear();
  listeners = undefined;
  inMemoryTurns.clear();
}

export function traceListenerCount(): number {
  return listeners?.size ?? 0;
}

export function subscribeTraceRefresh(listener: TraceListener): () => void {
  if (!listeners) return () => {};
  listeners.add(listener);
  return () => {
    listeners?.delete(listener);
  };
}

export function notifyTraceRefresh(sessionId: string): number {
  if (!listeners) return 0;
  for (const listener of listeners) listener(sessionId);
  return listeners.size;
}

export function setSessionTurns(sessionId: string, turns: Turn[]): void {
  inMemoryTurns.set(sessionId, turns);
}

export function getSessionTurns(sessionId: string): Turn[] {
  return inMemoryTurns.get(sessionId) ?? [];
}

export function listTrackedSessionIds(): string[] {
  return [...inMemoryTurns.keys()].sort((a, b) => a.localeCompare(b));
}

export function getTrackedSessionSummaries(
  now = Date.now()
): CachedSessionTotals[] {
  const summaries: CachedSessionTotals[] = [];
  for (const sessionId of listTrackedSessionIds()) {
    const turns = inMemoryTurns.get(sessionId) ?? [];
    const totals = sessionTotals(turns, now);
    summaries.push({
      sessionId,
      turns: totals.turns,
      activeMs: totals.activeMs,
      toolCalls: totals.toolCalls,
      subagents: totals.subagents,
      errors: totals.errors,
      updatedAt:
        totals.lastTurnAt !== null
          ? new Date(totals.lastTurnAt).toISOString()
          : new Date(now).toISOString(),
    });
  }
  return summaries;
}

export async function loadCachedSessionSummaries(
  host: Host
): Promise<CachedSessionTotals[]> {
  const keys = await host.storage.list({ prefix: 'cache/' });
  const rows: CachedSessionTotals[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<CachedSessionTotals>(key);
    if (stored?.value && typeof stored.value.sessionId === 'string') {
      rows.push(stored.value);
    }
  }
  return rows.sort((a, b) => a.sessionId.localeCompare(b.sessionId));
}

function toSpanKind(raw?: string): SpanKind | undefined {
  switch (raw) {
    case 'command':
    case 'tool':
    case 'read':
    case 'edit':
    case 'search':
    case 'web':
    case 'subagent':
    case 'thread':
    case 'waiting':
    case 'startup':
    case 'compaction':
    case 'background':
    case 'error':
      return raw;
    default:
      return undefined;
  }
}

function toSpanStatus(raw?: string): SpanStatus | undefined {
  switch (raw) {
    case 'running':
    case 'completed':
    case 'failed':
    case 'cancelled':
      return raw;
    default:
      return undefined;
  }
}

function toJournalFrameKind(
  kind: ProjectedJournalEntry['kind']
): JournalFrame['kind'] {
  if (kind === 'plan') return 'lifecycle';
  return kind;
}

export async function refreshSessionTraces(
  host: Host,
  sessionId: string
): Promise<Turn[]> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read')) {
    return getSessionTurns(sessionId);
  }
  const fetchJournal = host.data?.sessions?.journal;
  if (!fetchJournal) return getSessionTurns(sessionId);
  try {
    const entries = await fetchJournal(sessionId);
    if (host.context.signal.aborted || !Array.isArray(entries)) {
      return getSessionTurns(sessionId);
    }
    const frames: JournalFrame[] = entries.map((entry) => ({
      entryId: entry.entryId,
      at: entry.at,
      turn: entry.turn,
      kind: toJournalFrameKind(entry.kind),
      toolCallId: entry.toolCallId,
      parentToolCallId: entry.parentToolCallId ?? null,
      toolName: entry.toolName,
      toolKind: toSpanKind(entry.toolKind),
      status: toSpanStatus(entry.status),
      text: entry.text,
    }));
    const turns = buildTurnsFromFrames(frames);
    setSessionTurns(sessionId, turns);
    notifyTraceRefresh(sessionId);
    return turns;
  } catch {
    return getSessionTurns(sessionId);
  }
}

/** Stores numeric totals only (no prompt or tool text). */
export async function cacheSessionTotals(
  host: Host,
  sessionId: string,
  turns: readonly Turn[],
  now: number
): Promise<CachedSessionTotals> {
  const totals = sessionTotals(turns, now);
  const record: CachedSessionTotals = {
    sessionId,
    turns: totals.turns,
    activeMs: totals.activeMs,
    toolCalls: totals.toolCalls,
    subagents: totals.subagents,
    errors: totals.errors,
    updatedAt: new Date(now).toISOString(),
  };
  await host.storage.set(`cache/${sessionId}`, record);
  return record;
}

/** Deletes all package-owned cache and preference keys on explicit `delete-data`. */
export async function deletePackageData(host: Host): Promise<number> {
  let deleted = 0;
  for (const prefix of ['cache/', 'prefs/']) {
    const keys = await host.storage.list({ prefix });
    for (const key of keys) {
      await host.storage.delete(key);
      deleted += 1;
    }
  }
  return deleted;
}
