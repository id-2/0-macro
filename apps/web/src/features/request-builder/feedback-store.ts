import { COMPOSER_STORAGE_CLEARED } from '@core/auth/clear-composer-storage';
import {
  createUserScopedStorage,
  userScopedStorageKey,
} from '@core/util/userScopedStorage';
import { type Accessor, createMemo, createSignal, onCleanup } from 'solid-js';
import {
  acknowledge,
  type Feedback,
  HISTORY_LIMIT,
  type LibraryDelivery,
  type PickedCards,
  parseFeedback,
  type Sample,
  type Vote,
} from './core/feedback';

const PREFIX = 'request-options:feedback:v1';
const storage = createUserScopedStorage(PREFIX);
// A new chat can unmount its composer before the receipt arrives. Only
// update surviving attempts and wake readers across all open panes.
const [revision, refresh] = createSignal(0);
const volatile = new Map<string, Feedback>();
const empty: Feedback = { paused: false, rows: [] };

// A composer may already have unmounted by the time logout runs.
function clearTemporary() {
  volatile.clear();
}

function read(owner: string) {
  return volatile.get(owner) ?? parseFeedback(storage.read(owner));
}

function change(owner: string, update: (data: Feedback) => Feedback) {
  const previous = read(owner);
  const data = update(previous);
  if (data === previous) return;
  const raw = JSON.stringify(data);
  storage.write(owner, raw);
  if (storage.read(owner) === raw) volatile.delete(owner);
  else {
    // A full store may still let us delete an outdated record. Do not
    // restore it on reload after a pause, reset or corrected vote.
    storage.remove(owner);
    if (!volatile.size)
      window.addEventListener(COMPOSER_STORAGE_CLEARED, clearTemporary, {
        once: true,
      });
    volatile.set(owner, data);
  }
  refresh((v) => v + 1);
}

// Pausing stops new attempts and scoring. Finish linking or invalidating
// existing sends so a late receipt cannot leave a phantom pending attempt.
function updateRows(
  owner: string,
  update: (rows: Sample[]) => Sample[],
  finishPending = false
) {
  change(owner, (data) => {
    if (data.paused && !finishPending) return data;
    const rows = update(data.rows);
    return rows === data.rows ||
      (rows.length === data.rows.length &&
        rows.every((row, i) => row === data.rows[i]))
      ? data
      : { ...data, rows };
  });
}

export function discardLibraryDelivery(
  owner: string | undefined,
  sessionId: string,
  actionId: string
) {
  if (!owner) return;
  updateRows(
    owner,
    (rows) =>
      rows.map((row) =>
        row.sessionId === sessionId &&
        row.actionId === actionId &&
        row.outcome === 'waiting'
          ? { ...row, outcome: 'discarded' }
          : row
      ),
    true
  );
}

export function createFeedbackStore(account: Accessor<string | undefined>) {
  const [retired, retire] = createSignal(false);
  const owner = () => (retired() ? undefined : account());
  const clear = () => {
    volatile.clear();
    retire(true);
  };
  const sync = (event: StorageEvent) => {
    const id = owner();
    if (id && (!event.key || event.key === userScopedStorageKey(PREFIX, id))) {
      volatile.delete(id);
      refresh((v) => v + 1);
    }
  };
  window.addEventListener(COMPOSER_STORAGE_CLEARED, clear);
  window.addEventListener('storage', sync);
  onCleanup(() => {
    window.removeEventListener(COMPOSER_STORAGE_CLEARED, clear);
    window.removeEventListener('storage', sync);
  });
  const data = createMemo(() => {
    revision();
    const id = owner();
    return id ? read(id) : empty;
  });

  function begin(
    choice: PickedCards,
    json: boolean
  ): LibraryDelivery | undefined {
    const id = owner();
    if (!id || data().paused) return;
    let attempt: string;
    try {
      attempt = crypto.getRandomValues(new Uint32Array(4)).join('-');
    } catch {
      return;
    }
    const row: Sample = {
      attempt,
      json,
      workflow: choice.workflow,
      intent: choice.intent,
      cards: choice.cards,
      outcome: 'sending',
    };
    updateRows(id, (rows) => [...rows, row].slice(-HISTORY_LIMIT));
    return (receipt) =>
      updateRows(id, (rows) => acknowledge(rows, attempt, receipt), true);
  }

  return {
    owner,
    data,
    begin,
    temporary: () => {
      revision();
      const id = owner();
      return !!id && volatile.has(id);
    },
    pause: (paused: boolean) => {
      const id = owner();
      if (id) change(id, (data) => ({ ...data, paused }));
    },
    reset: () => {
      const id = owner();
      if (id) change(id, (data) => ({ ...data, rows: [] }));
    },
    settle: (updates: Sample[]) => {
      const id = owner();
      if (!id) return;
      const finished = new Map(
        updates
          .filter(
            (r) => r.outcome === 'completed' || r.outcome === 'interrupted'
          )
          .map((r) => [r.attempt, r])
      );
      updateRows(id, (rows) =>
        rows.map((row) =>
          row.outcome === 'waiting' ? (finished.get(row.attempt) ?? row) : row
        )
      );
    },
    vote: (attempt: string, vote: Vote | undefined) => {
      const id = owner();
      if (id)
        updateRows(id, (rows) =>
          rows.map((row) =>
            row.attempt === attempt && row.outcome === 'completed'
              ? { ...row, vote }
              : row
          )
        );
    },
  };
}

export type FeedbackStore = ReturnType<typeof createFeedbackStore>;
