/**
 * On-demand runs of `backgroundTask` contributions (`Host.tasks`, host feature
 * `taskRuns`). Runs live in the host, keyed by package and caller key, so a
 * chat card that unmounts while its chat is closed finds the run again.
 */

import { fireAndForget } from '@core/util/fireAndForget';
import { HostCallError } from './host-call-error';
import type {
  HostTasks,
  TaskRun,
  TaskRunFailure,
  TaskRunState,
} from '@rox-one/extension-sdk';

/** What one run ended with; `cancelled` is decided by the store, never here. */
export type TaskOutcome =
  | { ok: true; result: unknown }
  | { ok: false; reason: TaskRunFailure };

/** Runs the handler of `taskId`. Must settle; the store ignores it after a cancel. */
export type TaskExecutor = (
  taskId: string,
  run: {
    runId: string;
    input: unknown;
    signal: AbortSignal;
    progress: (fraction: number, label?: string) => void;
  }
) => Promise<TaskOutcome>;

/** `owner` is the activation signal of the `Host.tasks` that started it. */
type Entry = { run: TaskRun; controller: AbortController; owner: AbortSignal };

export type TaskRuns = {
  /** The `Host.tasks` of one activation; `signal` aborting cancels its running runs. */
  forPackage(
    packageId: string,
    execute: TaskExecutor,
    signal: AbortSignal
  ): HostTasks;
  get(packageId: string, key: string): TaskRun | undefined;
  watch(
    packageId: string,
    key: string,
    listener: (run: TaskRun) => void
  ): () => void;
  cancel(packageId: string, key: string): void;
  /** Cancels every running run of the package, before its `deactivate` runs. */
  cancelPackage(packageId: string): void;
};

/** Finished runs kept for reconnecting cards; older ones are dropped first. */
const MAX_FINISHED_RUNS = 100;

export function createTaskRuns(): TaskRuns {
  const entries = new Map<string, Entry>();
  const listeners = new Map<string, Set<(run: TaskRun) => void>>();
  const id = (packageId: string, key: string) => `${packageId}\n${key}`;

  // Updates go out in order: a listener that starts a run again while one is
  // delivered queues the new run's updates behind it.
  const pending: (() => void)[] = [];
  let delivering = false;
  const deliver = (runKey: string, run: TaskRun) => {
    for (const listener of [...(listeners.get(runKey) ?? [])])
      pending.push(() => listener(run));
    if (delivering) return;
    delivering = true;
    try {
      for (let next = pending.shift(); next; next = pending.shift()) {
        // A throwing listener (package code) must not stop the bookkeeping.
        try {
          next();
        } catch {}
      }
    } finally {
      delivering = false;
    }
  };

  const set = (runKey: string, entry: Entry, state: TaskRunState) => {
    entry.run = { ...entry.run, state };
    deliver(runKey, entry.run);
    if (state.status === 'running' || entries.get(runKey) !== entry) return;
    // The newest finished run is kept last, so trimming drops the oldest.
    entries.delete(runKey);
    entries.set(runKey, entry);
    const finished = [...entries].filter(
      ([, e]) => e.run.state.status !== 'running'
    );
    for (const [key] of finished.slice(0, -MAX_FINISHED_RUNS))
      entries.delete(key);
  };
  const running = (runKey: string, entry: Entry) =>
    entries.get(runKey) === entry && entry.run.state.status === 'running';

  const cancel = (packageId: string, key: string) => {
    const runKey = id(packageId, key);
    const entry = entries.get(runKey);
    if (!entry || !running(runKey, entry)) return;
    set(runKey, entry, { status: 'cancelled' });
    entry.controller.abort();
  };

  const watch: TaskRuns['watch'] = (packageId, key, listener) => {
    const runKey = id(packageId, key);
    const bucket = listeners.get(runKey) ?? new Set();
    listeners.set(runKey, bucket);
    bucket.add(listener);
    return () => {
      bucket.delete(listener);
      if (bucket.size === 0) listeners.delete(runKey);
    };
  };

  return {
    get: (packageId, key) => entries.get(id(packageId, key))?.run,
    watch,
    cancel,
    cancelPackage(packageId) {
      for (const [runKey, entry] of [...entries])
        if (runKey.startsWith(`${packageId}\n`) && running(runKey, entry))
          cancel(packageId, entry.run.key);
    },
    forPackage(packageId, execute, signal) {
      const stops = new Set<() => void>();
      // Turning the package off (also on a profile switch) cancels its runs,
      // forgets their results and drops its watchers: a later activation
      // neither sees them nor reports to them.
      signal.addEventListener(
        'abort',
        () => {
          for (const stop of stops) stop();
          stops.clear();
          for (const [runKey, entry] of [...entries]) {
            if (entry.owner !== signal) continue;
            cancel(packageId, entry.run.key);
            entries.delete(runKey);
          }
        },
        { once: true }
      );
      return {
        start(taskId, key, input) {
          if (signal.aborted) throw new HostCallError('deactivated');
          const runKey = id(packageId, key);
          const existing = entries.get(runKey);
          const status = existing?.run.state.status;
          if (existing && (status === 'running' || status === 'done'))
            return existing.run;
          const entry: Entry = {
            run: {
              runId: crypto.randomUUID(),
              key,
              taskId,
              state: { status: 'running' },
            },
            controller: new AbortController(),
            owner: signal,
          };
          entries.set(runKey, entry);
          set(runKey, entry, entry.run.state);
          // A listener may have cancelled it already.
          if (!running(runKey, entry)) return entry.run;
          const settleRun = async () => {
            const ended = await execute(taskId, {
              runId: entry.run.runId,
              input,
              signal: entry.controller.signal,
              progress: (fraction, label) => {
                if (!running(runKey, entry) || !Number.isFinite(fraction))
                  return;
                set(runKey, entry, {
                  status: 'running',
                  progress: Math.min(1, Math.max(0, fraction)),
                  ...(label === undefined ? {} : { label: String(label) }),
                });
              },
            });
            if (!running(runKey, entry)) return;
            set(
              runKey,
              entry,
              ended.ok
                ? { status: 'done', result: ended.result }
                : { status: 'failed', reason: ended.reason }
            );
            // A run that timed out or threw may still hold work: stop it.
            if (!ended.ok) entry.controller.abort();
          };
          fireAndForget(settleRun(), 'extension-host');
          return entry.run;
        },
        // A kept `Host.tasks` of an earlier activation sees nothing.
        get: (key) =>
          signal.aborted ? undefined : entries.get(id(packageId, key))?.run,
        watch: (key, listener) => {
          if (signal.aborted) return () => {};
          const unwatch = watch(packageId, key, listener);
          const stop = () => {
            unwatch();
            stops.delete(stop);
          };
          stops.add(stop);
          return stop;
        },
        cancel: (key) => {
          if (!signal.aborted) cancel(packageId, key);
        },
      };
    },
  };
}
