// Per-activation live trace hub & cache storage for `rox.agent-traces`.
//
// Caches only numeric turn totals (`cache/<sessionId>`) — never prompts,
// arguments, or raw tool outputs. Disabling drops all listeners while keeping
// user preferences; `deletePackageData` removes both cache and preferences.

import type { Host } from '@macro-inc/extension-sdk';
import { sessionTotals } from './insights';
import type { Turn } from './trace';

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
