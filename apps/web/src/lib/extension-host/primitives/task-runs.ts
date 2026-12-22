/**
 * On-demand runs of `backgroundTask` contributions (`Host.tasks`, host feature
 * `taskRuns`). Runs live in the host, keyed by package and caller key, so a
 * chat card that unmounts while its chat is closed finds the run again.
 */

import { fireAndForget } from '@core/util/fireAndForget';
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

type Entry = { run: TaskRun; controller: AbortController };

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
};

export function createTaskRuns(): TaskRuns {
  const entries = new Map<string, Entry>();
  const listeners = new Map<string, Set<(run: TaskRun) => void>>();
  const id = (packageId: string, key: string) => `${packageId}\n${key}`;

  const set = (runKey: string, entry: Entry, state: TaskRunState) => {
    entry.run = { ...entry.run, state };
    for (const listener of [...(listeners.get(runKey) ?? [])])
      listener(entry.run);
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
    let bucket = listeners.get(runKey);
    if (!bucket) listeners.set(runKey, (bucket = new Set()));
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
    forPackage(packageId, execute, signal) {
      const own = new Set<string>();
      signal.addEventListener(
        'abort',
        () => {
          for (const key of own) cancel(packageId, key);
        },
        { once: true }
      );
      return {
        start(taskId, key, input) {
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
          };
          entries.set(runKey, entry);
          own.add(key);
          set(runKey, entry, entry.run.state);
          if (signal.aborted) {
            cancel(packageId, key);
            return entry.run;
          }
          const outcome = execute(taskId, {
            runId: entry.run.runId,
            input,
            signal: entry.controller.signal,
            progress: (fraction, label) => {
              if (!running(runKey, entry) || !Number.isFinite(fraction)) return;
              set(runKey, entry, {
                status: 'running',
                progress: Math.min(1, Math.max(0, fraction)),
                ...(label === undefined ? {} : { label: String(label) }),
              });
            },
          }).then((ended) => {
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
          });
          fireAndForget(outcome, 'extension-host');
          return entry.run;
        },
        get: (key) => entries.get(id(packageId, key))?.run,
        watch: (key, listener) => watch(packageId, key, listener),
        cancel: (key) => cancel(packageId, key),
      };
    },
  };
}
