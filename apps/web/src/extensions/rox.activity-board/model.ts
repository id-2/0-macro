// Client model for `rox.activity-board` (B14): grouping, freshness/staleness,
// duplicate-free reconnect reconciliation, dismissals and delete-data.

import type { Host } from '@macro-inc/extension-sdk';

export type BoardColumn = 'working' | 'attention' | 'completed' | 'failed';
export type ExecutorHealth = 'connected' | 'offline' | 'reconnecting';
export type Freshness =
  | { state: 'live' }
  | { state: 'stale'; sinceMs: number }
  | { state: 'recovering' };

export interface ActivityCard {
  readonly sessionId: string;
  readonly projectId: string;
  readonly projectName: string;
  readonly title: string;
  readonly executorId: string;
  readonly executorHealth: ExecutorHealth;
  readonly column: BoardColumn;
  readonly completedAtMs?: number;
  readonly sequence: number;
}

export interface BoardState {
  readonly cardsBySession: Map<string, ActivityCard>;
  readonly seenEvents: Set<string>;
  sourceConnected: boolean;
  disconnectedSinceMs?: number;
  lastConfirmedAtMs?: number;
}

export function createBoardState(): BoardState {
  return {
    cardsBySession: new Map(),
    seenEvents: new Set(),
    sourceConnected: true,
  };
}

export function applyBoardEvent(
  state: BoardState,
  eventId: string,
  card: ActivityCard,
  nowMs: number
): boolean {
  if (state.seenEvents.has(eventId)) return false;
  state.seenEvents.add(eventId);
  const existing = state.cardsBySession.get(card.sessionId);
  if (existing && card.sequence < existing.sequence) return false;
  state.cardsBySession.set(card.sessionId, card);
  state.sourceConnected = true;
  state.disconnectedSinceMs = undefined;
  state.lastConfirmedAtMs = nowMs;
  return true;
}

export function markSourceDisconnected(state: BoardState, nowMs: number): void {
  if (!state.sourceConnected) return;
  state.sourceConnected = false;
  state.disconnectedSinceMs = state.lastConfirmedAtMs ?? nowMs;
}

export function computeFreshness(
  state: BoardState,
  nowMs: number,
  staleAfterSeconds: number
): Freshness {
  const thresholdMs = staleAfterSeconds * 1000;
  if (!state.sourceConnected) {
    const since = state.disconnectedSinceMs ?? nowMs;
    return nowMs - since >= thresholdMs
      ? { state: 'stale', sinceMs: since }
      : { state: 'recovering' };
  }
  if (
    state.lastConfirmedAtMs !== undefined &&
    nowMs - state.lastConfirmedAtMs >= thresholdMs
  ) {
    return { state: 'stale', sinceMs: state.lastConfirmedAtMs };
  }
  return { state: 'live' };
}

export function groupCardsByProject(
  state: BoardState
): { projectId: string; projectName: string; cards: ActivityCard[] }[] {
  const map = new Map<
    string,
    { projectId: string; projectName: string; cards: ActivityCard[] }
  >();
  for (const card of state.cardsBySession.values()) {
    const entry = map.get(card.projectId) ?? {
      projectId: card.projectId,
      projectName: card.projectName,
      cards: [],
    };
    entry.cards.push(card);
    map.set(card.projectId, entry);
  }
  return [...map.values()].sort((a, b) =>
    a.projectId.localeCompare(b.projectId)
  );
}

export async function dismissAttentionCard(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`dismissals/${sessionId}`, {
    dismissedAt: Date.now(),
  });
}

export async function deleteAllActivityBoardData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
