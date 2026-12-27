import { createSignal } from 'solid-js';
import { resetSessionStageCursors } from '../agent-session/rox-stage';
import {
  projectRoxActivity,
  type RoxStage,
  type SessionStage,
} from './overview';

export type { RoxStage } from './overview';

/** Window-local projection of existing transport events. No prompt content,
 * transcript, or persisted activity. AppProviders clears it on identity change.
 */
type Live = SessionStage & { until: number; queueUntil: number };
const sessions = new Map<string, Live>();
const holds = new Set<symbol>();
const capture = new Set<symbol>();
const transfers = new Set<symbol>();
const [read, publish] = createSignal({
  sessions: [] as SessionStage[],
  listening: false,
  syncing: false,
  held: false,
});
let expiry: ReturnType<typeof setTimeout> | undefined;
let sequence = 0;

/** Untracked session state before queue and global priorities are applied. */
export function roxSessionStage(id: string): RoxStage | undefined {
  return sessions.get(id)?.stage;
}

export function roxOverview(focus?: string) {
  const snapshot = read();
  return projectRoxActivity(
    snapshot.sessions,
    snapshot.listening,
    snapshot.syncing,
    focus,
    snapshot.held
  );
}

function lifetime(stage: RoxStage) {
  if (stage === 'idle') return 0;
  if (stage === 'done' || stage === 'cancelled') return 3500;
  if (stage === 'error') return 12000;
  if (stage === 'approval' || stage === 'paused') return 30 * 60_000;
  return 120_000;
}

function refresh() {
  clearTimeout(expiry);
  const now = Date.now();
  let next = Infinity;
  const rows: SessionStage[] = [];
  for (const [id, item] of sessions) {
    if (item.until <= now) item.stage = 'idle';
    if (item.queueUntil <= now) item.queued = false;
    if (item.stage === 'idle' && !item.queued) {
      sessions.delete(id);
      continue;
    }
    if (item.queued) next = Math.min(next, item.queueUntil);
    if (item.stage !== 'idle') next = Math.min(next, item.until);
    rows.push({
      id,
      stage: item.stage,
      queued: item.queued,
      changed: item.changed,
    });
  }
  publish({
    sessions: rows,
    listening: capture.size > 0,
    syncing: transfers.size > 0,
    held: holds.size > 0,
  });
  if (Number.isFinite(next)) expiry = setTimeout(refresh, next - now);
}

function row(id: string): Live {
  return (
    sessions.get(id) ?? {
      id,
      stage: 'idle',
      queued: false,
      until: 0,
      queueUntil: 0,
      changed: 0,
    }
  );
}

export function publishRoxStage(id: string, stage: RoxStage) {
  if (!id) return;
  const item = row(id);
  // Heartbeats extend the lease without replaying animations or publishing on
  // every token. The outstanding expiry callback re-evaluates extended leases.
  if (item.stage === stage) {
    if (
      stage !== 'done' &&
      stage !== 'error' &&
      stage !== 'cancelled' &&
      stage !== 'idle'
    ) {
      item.until = Date.now() + lifetime(stage);
    }
    return;
  }
  item.stage = stage;
  item.until = Date.now() + lifetime(stage);
  item.changed = ++sequence;
  sessions.set(id, item);
  refresh();
}

export function setRoxQueue(id: string, queued: boolean) {
  if (!id) return;
  const item = row(id);
  item.queueUntil = queued ? Date.now() + 30 * 60_000 : 0;
  if (item.queued === queued) return;
  item.queued = queued;
  sessions.set(id, item);
  refresh();
}

/** Leases overlap. A stale release cannot end a new account's capture. */
export function beginRoxActivity(stage: 'listening' | 'syncing' | 'paused') {
  const pool =
    stage === 'listening' ? capture : stage === 'paused' ? holds : transfers;
  const ticket = Symbol(stage);
  pool.add(ticket);
  if (pool.size === 1) refresh();
  return () => {
    if (pool.delete(ticket) && !pool.size) refresh();
  };
}

export function clearRoxActivity() {
  resetSessionStageCursors();
  sessions.clear();
  capture.clear();
  holds.clear();
  transfers.clear();
  sequence = 0;
  refresh();
}
