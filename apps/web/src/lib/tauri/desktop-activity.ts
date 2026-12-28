import { subscribeSessionTurns } from '@core/agent-session/session-turn';
import { measuredUploadProgress } from '@core/component/UploadProgress/uploadProgress';
import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult } from '@core/util/result';
import { observeTransfers, transferCounts } from '@core/util/rox-activity';
import type { subscribeAgentSessionRows } from '@queries/agent-session/list-sync';
import { Telemetry } from '@rox-one/observability';
import { emitTo, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { type Accessor, createEffect, createSignal, onCleanup } from 'solid-js';
import { desktopPlans } from './desktop-activity-plans';

export type Transfer = ReturnType<typeof transferCounts> & {
  transfer: 'idle' | 'success' | 'error';
};

const EMPTY: Transfer = { uploads: 0, downloads: 0, transfer: 'idle' };

// Count sessions, not frames. The row feed also covers unopened conversations.
// Keep only active IDs in memory and show a failed transition briefly, never a
// historical failure first read when opening a transcript.
function sessionCounts(changed: () => void) {
  const running = new Set<string>();
  const waiting = new Set<string>();
  const failures = new Map<string, ReturnType<typeof setTimeout>>();
  const update = (id: string, turn: string | null | undefined) => {
    if (turn === undefined) return; // Log activity alone carries no turn.
    // Keep start order even when a live row repeats the same state.
    const active = running.has(id);
    const blocked = waiting.has(id);
    if (turn === 'failed' && (active || blocked)) {
      failures.set(
        id,
        setTimeout(() => {
          failures.delete(id);
          changed();
        }, 5000)
      );
    } else if (turn !== 'failed') {
      clearTimeout(failures.get(id));
      failures.delete(id);
    }
    if (turn === 'starting' || turn === 'running' || turn === 'stopping')
      running.add(id);
    else running.delete(id);
    if (turn === 'blocked') waiting.add(id);
    else waiting.delete(id);
    changed();
  };
  onCleanup(() => {
    for (const timer of failures.values()) clearTimeout(timer);
  });
  return {
    update,
    target: (action: 'waiting' | 'failed') =>
      (action === 'waiting' ? waiting : failures).keys().next().value,
    progress(plans: ReadonlyMap<string, number>) {
      const values: number[] = [];
      for (const id of running) {
        const percent = plans.get(id);
        if (percent !== undefined) values.push(percent);
        if (values.length === 3) break;
      }
      return values;
    },
    counts: () => ({
      running: running.size,
      waiting: waiting.size,
      failed: failures.size,
    }),
  };
}

type Report = Transfer & {
  running: number;
  waiting: number;
  failed: number;
  connected: boolean;
  locale: 'ru' | 'en';
  reducedMotion: boolean;
  progress?: number[];
  uploadProgress?: number[];
};

// Shared by all account mounts within this document. A lost acknowledgement
// must not block sign-out, and a late report must not replace a newer one.
let sequence = 0;
let generation = 0;
// Older desktop builds reject the entire report on an unknown field.
let supportsProgress = false;
async function publish(payload: Report) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      emitTo({ kind: 'App' }, 'rox-desktop-activity', {
        ...payload,
        generation,
        sequence: ++sequence,
      }),
      new Promise<never>((_, reject) => {
        timer = setTimeout(
          () => reject(new Error('Activity IPC timeout')),
          2000
        );
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

// The native status belongs to the main window, so one sender spans account
// changes. At most one reset and one current snapshot can wait behind IPC.
export function createDesktopReporter() {
  const queue: { payload: Report; force: boolean; retry?: boolean }[] = [];
  let sending = false;
  let delivered: string | undefined;

  async function flush() {
    if (sending) return;
    sending = true;
    try {
      while (queue.length) {
        const item = queue.shift();
        if (!item) break;
        const { payload } = item;
        const key = JSON.stringify(payload);
        if (!item.force && delivered === key) continue;
        const result = await catchToResult(() => publish(payload));
        if (result.isOk()) {
          delivered = key;
          continue;
        }
        delivered = undefined;
        // Sign-out may be the last event. Retry once, never replay stale totals.
        if (!item.retry && (!payload.connected || !queue.length)) {
          queue.unshift({ ...item, retry: true });
        } else {
          Telemetry.error(result.error, { surface: 'desktop-activity' });
        }
      }
    } finally {
      sending = false;
    }
  }

  return (payload: Report, force = false) => {
    if (!payload.connected) queue.length = 0;
    else if (queue.at(-1)?.payload.connected) {
      const replaced = queue.pop();
      force ||= !!replaced?.force;
    }
    queue.push({ payload, force });
    fireAndForget(flush(), 'desktop-activity');
  };
}

export function connectDesktopActivity(options: {
  report: ReturnType<typeof createDesktopReporter>;
  user: string;
  language: Accessor<string>;
  subscribeRows: typeof subscribeAgentSessionRows;
  open: (
    target: 'agents' | 'transfers',
    transfers: Accessor<Transfer>,
    session?: Accessor<string | undefined>
  ) => void;
}) {
  const webview = getCurrentWebviewWindow();
  let closed = false;
  let menu: 'idle' | 'connecting' | 'ready' = 'idle';
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unlisten: UnlistenFn[] = [];
  const media = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  const [transfers, setTransfers] = createSignal(EMPTY);
  const sessions = sessionCounts(schedule);
  let locale: 'ru' | 'en' = 'en';
  let plans = new Map<string, number>();
  let uploads: number[] = [];

  // Only bounded metadata crosses IPC. An older binary simply has no listener.
  function send(force = false) {
    if (menu !== 'ready' || closed) return;
    const progress = supportsProgress ? sessions.progress(plans) : [];
    const uploadProgress = supportsProgress
      ? uploads.slice(0, transfers().uploads)
      : [];
    options.report(
      {
        ...sessions.counts(),
        ...transfers(),
        ...(progress.length && { progress }),
        ...(uploadProgress.length && { uploadProgress }),
        locale,
        connected: true,
        reducedMotion: media?.matches ?? false,
      },
      force
    );
  }
  function schedule() {
    if (menu !== 'ready' || closed || timer !== undefined) return;
    timer = setTimeout(() => {
      timer = undefined;
      send();
    }, 100);
  }
  createEffect(() => {
    locale = options.language() === 'ru' ? 'ru' : 'en';
    schedule();
  });
  createEffect(() => {
    plans = desktopPlans(options.user);
    if (supportsProgress) schedule();
  });
  createEffect(() => {
    uploads = measuredUploadProgress();
    if (supportsProgress) schedule();
  });
  onCleanup(subscribeSessionTurns(sessions.update));
  onCleanup(
    options.subscribeRows((viewer, id, turn) => {
      if (!closed && viewer === options.user) sessions.update(id, turn);
    })
  );
  onCleanup(
    observeTransfers((state) => {
      setTransfers({
        ...transferCounts(),
        transfer: state === 'error' || state === 'success' ? state : 'idle',
      });
      schedule();
    })
  );
  media?.addEventListener?.('change', schedule);

  // A newly created window acknowledges readiness only after menu callbacks
  // are installed, so a click that triggered window creation can be replayed.
  async function subscribe(event: string, handler: (value: unknown) => void) {
    const stop = await webview.listen(event, ({ payload }) => handler(payload));
    if (closed) fireAndForget(stop(), 'desktop-activity');
    else unlisten.push(stop);
  }
  async function start() {
    if (closed || menu === 'connecting') return;
    if (menu === 'ready') return send(true);
    menu = 'connecting';
    const result = await catchToResult(() =>
      subscribe('rox-desktop-open', (action) => {
        if (closed) return;
        if (action === 'agents' || action === 'transfers') {
          options.open(action, transfers);
        } else if (action === 'waiting' || action === 'failed') {
          // The shell can name a destination, never an ID or a route.
          options.open('agents', transfers, () => sessions.target(action));
        } else if (
          action &&
          typeof action === 'object' &&
          'generation' in action &&
          typeof action.generation === 'number' &&
          Number.isSafeInteger(action.generation) &&
          action.generation >= generation &&
          action.generation <= 0xffffffff
        ) {
          const next =
            'supportsProgress' in action && action.supportsProgress === true;
          const restarted = action.generation !== generation;
          if (!restarted && (supportsProgress || !next)) return;
          generation = action.generation;
          supportsProgress = next;
          // Same generation only needs a new report if the data changed.
          send(restarted);
        }
      })
    );
    if (closed) return;
    if (result.isErr()) {
      menu = 'idle';
      Telemetry.error(result.error, { surface: 'desktop-activity' });
      return;
    }
    menu = 'ready';
    send(true);
  }
  // Only the menu callback gates readiness. Focus can retry a failed menu
  // subscription, but activity still works if focus events are unavailable.
  const reconnect = () => fireAndForget(start(), 'desktop-activity');
  fireAndForget(subscribe('rox-desktop-ready', reconnect), 'desktop-activity');
  reconnect();
  onCleanup(() => {
    closed = true;
    clearTimeout(timer);
    media?.removeEventListener?.('change', schedule);
    for (const stop of unlisten) fireAndForget(stop(), 'desktop-activity');
    options.report({
      ...EMPTY,
      running: 0,
      waiting: 0,
      failed: 0,
      connected: false,
      reducedMotion: media?.matches ?? false,
      locale,
    });
  });
}
