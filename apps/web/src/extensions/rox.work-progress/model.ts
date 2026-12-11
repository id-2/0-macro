// Read side of `rox.work-progress` for the web module. The server module
// (crates/extension_packages/src/work_progress) is the only writer; this file
// reads the same package storage keys and repeats its progress math so the
// panel and the card show the numbers the tools return.
//
// Progress math adapted from `src/tasks.ts` of @deepseek-ai/dsh-timeline
// (MIT, Copyright (c) 2026 Magolor; Copyright (c) 2026 DeepSeek).

import type { Host } from '@macro-inc/extension-sdk';

export type TaskStatus = 'pending' | 'active' | 'done' | 'blocked' | 'retired';

export const TASK_STATUSES: readonly TaskStatus[] = [
  'pending',
  'active',
  'done',
  'blocked',
  'retired',
];

/** One task as stored at `tree/<sessionId>/<taskId>`. */
export interface Task {
  readonly id: string;
  readonly parent: string | null;
  readonly title: string;
  readonly weight: number;
  readonly status: TaskStatus;
  readonly note: string;
  readonly source: 'agent' | 'plan';
  readonly revisions: number;
  readonly updatedAt: number;
}

/** Session index as stored at `meta/<sessionId>`. */
export interface Meta {
  readonly order: readonly string[];
  readonly startedAt: number | null;
  readonly changedAt: number | null;
  readonly reportEnds: readonly number[];
}

/** One report as stored at `report/<sessionId>/<level>/<start>`. */
export interface Report {
  readonly level: number;
  readonly start: number;
  readonly end: number;
  readonly text: string;
  readonly completed: readonly string[];
  readonly done: number;
  readonly total: number;
}

export interface Measure {
  readonly progress: number;
  readonly done: number;
  readonly total: number;
}

export interface ProgressView {
  readonly sessionId: string;
  readonly tasks: readonly Task[];
  readonly measures: ReadonlyMap<string | null, Measure>;
  readonly reports: readonly Report[];
}

export const taskKey = (sessionId: string, taskId: string) =>
  `tree/${sessionId}/${taskId}`;
export const metaKey = (sessionId: string) => `meta/${sessionId}`;
export const reportPrefix = (sessionId: string) => `report/${sessionId}/`;

/** Weighted progress of every task and of the virtual root (`null`). Retired tasks are left out. */
export function measure(tasks: readonly Task[]): Map<string | null, Measure> {
  const children = new Map<string | null, Task[]>();
  for (const task of tasks) {
    if (task.status === 'retired') continue;
    const siblings = children.get(task.parent);
    if (siblings === undefined) children.set(task.parent, [task]);
    else siblings.push(task);
  }
  const out = new Map<string | null, Measure>();
  const visit = (id: string | null): Measure | undefined => {
    const rows = children.get(id);
    if (rows === undefined) return undefined;
    let weighted = 0;
    let weights = 0;
    let done = 0;
    let total = 0;
    let allDone = true;
    for (const task of rows) {
      const m = visit(task.id) ?? {
        progress: task.status === 'done' ? 1 : 0,
        done: task.status === 'done' ? 1 : 0,
        total: 1,
      };
      out.set(task.id, m);
      const w = Math.max(1, task.weight);
      weighted += w * m.progress;
      weights += w;
      done += m.done;
      total += m.total;
      allDone &&= m.progress >= 1;
    }
    const m = {
      progress: allDone ? 1 : Math.min(0.9999, weighted / weights),
      done,
      total,
    };
    out.set(id, m);
    return m;
  };
  visit(null);
  return out;
}

/** Depth of each task below the roots, for indentation. */
export function depths(tasks: readonly Task[]): Map<string, number> {
  const byId = new Map(tasks.map((t) => [t.id, t]));
  const out = new Map<string, number>();
  for (const task of tasks) {
    let depth = 0;
    let parent = task.parent;
    while (parent !== null && depth < 32) {
      depth += 1;
      parent = byId.get(parent)?.parent ?? null;
    }
    out.set(task.id, depth);
  }
  return out;
}

/**
 * Loads the tree and reports of one session. `sessions.get` runs first, so a
 * session the user cannot open fails with `not_found` and no package data is read.
 */
export async function loadProgress(
  host: Host,
  sessionId: string
): Promise<ProgressView> {
  await host.data.sessions.get(sessionId);
  const meta = (await host.storage.get<Meta>(metaKey(sessionId)))?.value;
  const tasks: Task[] = [];
  for (const id of meta?.order ?? []) {
    const stored = await host.storage.get<Task>(taskKey(sessionId, id));
    if (stored !== undefined) tasks.push(stored.value);
  }
  const reports: Report[] = [];
  for (const key of await host.storage.list({
    prefix: reportPrefix(sessionId),
    limit: 50,
  })) {
    const stored = await host.storage.get<Report>(key);
    if (stored !== undefined) reports.push(stored.value);
  }
  reports.sort((a, b) => b.end - a.end);
  return { sessionId, tasks, measures: measure(tasks), reports };
}

/** Same rule as the server: 1 to 5 ascending integers from 15 to 10080. */
export function validIntervals(minutes: readonly number[]): boolean {
  return (
    minutes.length >= 1 &&
    minutes.length <= 5 &&
    minutes.every((m) => Number.isInteger(m) && m >= 15 && m <= 10080) &&
    minutes.every((m, i) => i === 0 || m > (minutes[i - 1] ?? 0))
  );
}

/** Parses "15, 60, 240" into minutes; `undefined` when invalid. */
export function parseIntervals(text: string): number[] | undefined {
  const parts = text.split(/[\s,]+/).filter((p) => p !== '');
  const minutes = parts.map(Number);
  return validIntervals(minutes) ? minutes : undefined;
}
