import { subscribeSessionTurns } from '@core/agent-session/session-turn';
import { fireAndForget } from '@core/util/fireAndForget';
import { observeTransfers, transferCounts } from '@core/util/rox-activity';
import type { subscribeAgentSessionRows } from '@queries/agent-session/list-sync';
import { emitTo, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { type Accessor, createEffect, createSignal, onCleanup } from 'solid-js';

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
    const active = running.delete(id);
    const blocked = waiting.delete(id);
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
    if (turn === 'blocked') waiting.add(id);
    changed();
  };
  onCleanup(() => {
    for (const timer of failures.values()) clearTimeout(timer);
  });
  return {
    update,
    counts: () => ({
      running: running.size,
      waiting: waiting.size,
      failed: failures.size,
    }),
  };
}

export function connectDesktopActivity(options: {
  user: string;
  language: Accessor<string>;
  subscribeRows: typeof subscribeAgentSessionRows;
  open: (target: 'agents' | 'transfers', transfers: Accessor<Transfer>) => void;
}) {
  const webview = getCurrentWebviewWindow();
  let closed = false;
  let ready = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const unlisten: UnlistenFn[] = [];
  const media = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  const [transfers, setTransfers] = createSignal(EMPTY);
  const sessions = sessionCounts(schedule);
  let locale: 'ru' | 'en' = 'en';
  let previous: string | undefined;

  // Only bounded metadata crosses IPC. An older binary simply has no listener.
  function send(force = false) {
    if (!ready || closed) return;
    const payload = {
      ...sessions.counts(),
      ...transfers(),
      locale,
      connected: true,
      reducedMotion: media?.matches ?? false,
    };
    const key = JSON.stringify(payload);
    if (!force && previous === key) return;
    previous = key;
    fireAndForget(
      emitTo({ kind: 'App' }, 'rox-desktop-activity', payload),
      'desktop-activity'
    );
  }
  function schedule() {
    if (!ready || closed || timer !== undefined) return;
    timer = setTimeout(() => {
      timer = undefined;
      send();
    }, 100);
  }
  createEffect(() => {
    locale = options.language() === 'ru' ? 'ru' : 'en';
    schedule();
  });
  onCleanup(subscribeSessionTurns(sessions.update));
  onCleanup(
    options.subscribeRows((viewer, id, turn) => {
      if (viewer === options.user) sessions.update(id, turn);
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
    await Promise.all([
      subscribe('rox-desktop-open', (action) => {
        if (!closed && (action === 'agents' || action === 'transfers'))
          options.open(action, transfers);
      }),
      subscribe('rox-desktop-ready', () => send(true)),
    ]);
    ready = true;
    send(true);
  }
  fireAndForget(start(), 'desktop-activity');
  onCleanup(() => {
    closed = true;
    clearTimeout(timer);
    media?.removeEventListener?.('change', schedule);
    for (const stop of unlisten) fireAndForget(stop(), 'desktop-activity');
    fireAndForget(
      emitTo({ kind: 'App' }, 'rox-desktop-activity', {
        ...EMPTY,
        running: 0,
        waiting: 0,
        failed: 0,
        connected: false,
        reducedMotion: media?.matches ?? false,
        locale,
      }),
      'desktop-activity'
    );
  });
}
