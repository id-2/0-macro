/**
 * Live run status per session, for the lifetime of one activation. Created in
 * `activate`, cleared in `deactivate`: no listener or entry survives disable.
 */
import { createStore, reconcile } from 'solid-js/store';
import { nextRunStatus, type RunStatus } from './lifecycle';

export type RunStore = ReturnType<typeof createRunStore>;

export function createRunStore() {
  const [status, setStatus] = createStore<Record<string, RunStatus>>({});
  return {
    status,
    apply(sessionId: string, incoming: RunStatus) {
      setStatus(sessionId, nextRunStatus(status[sessionId], incoming));
    },
    clear() {
      setStatus(reconcile({}));
    },
    size: () => Object.keys(status).length,
  };
}

let current: RunStore | undefined;

export const runStore = {
  open(): RunStore {
    current = createRunStore();
    return current;
  },
  get(): RunStore | undefined {
    return current;
  },
  close() {
    current?.clear();
    current = undefined;
  },
};
