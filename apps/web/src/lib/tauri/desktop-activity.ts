import { subscribeSessionTurns } from '@core/agent-session/session-turn';
import { measuredUploadProgress } from '@core/component/UploadProgress/uploadProgress';
import type { Material } from '@core/identity/finish';
import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult } from '@core/util/result';
import { observeTransfers, transferCounts } from '@core/util/rox-activity';
import type { subscribeAgentSessionRows } from '@queries/agent-session/list-sync';
import { Telemetry } from '@rox-one/observability';
import { emitTo, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
} from 'solid-js';
import { bindActivityTargets } from './activity-link';
import { createActivityReporter } from './activity-reporter';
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
    // Only a runtime disconnect during work warrants attention. Historical
    // interruptions must never become an alert when reopening a transcript.
    const interrupted = turn === 'failed' || turn === 'disconnected';
    if (interrupted && (active || blocked)) {
      failures.set(
        id,
        setTimeout(() => {
          failures.delete(id);
          changed();
        }, 5000)
      );
    } else if (!interrupted) {
      clearTimeout(failures.get(id));
      failures.delete(id);
    }
    if (turn === 'starting' || turn === 'running' || turn === 'stopping')
      running.add(id);
    else running.delete(id);
    // The fold emits blocked only for a permission, elicitation or approval.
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
      if (!plans.size) return values;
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

// One signed-in owner observes the same sessions on desktop and iOS.
// Only the snapshot (counts and measured percentages) can leave the window.
// A notification action resolves a still-relevant local destination on tap.
export function createActivitySnapshot(
  user: string,
  subscribeRows: typeof subscribeAgentSessionRows
) {
  let closed = false;
  const [revision, update] = createSignal(0);
  const sessions = sessionCounts(() => update((n) => n + 1));
  const plans = createMemo(() => desktopPlans(user));
  const [transfers, setTransfers] = createSignal(EMPTY);
  onCleanup(subscribeSessionTurns(sessions.update));
  onCleanup(
    subscribeRows((viewer, id, turn) => {
      if (!closed && viewer === user) sessions.update(id, turn);
    })
  );
  onCleanup(
    observeTransfers((state) => {
      setTransfers({
        ...transferCounts(),
        transfer: state === 'error' || state === 'success' ? state : 'idle',
      });
    })
  );
  onCleanup(() => {
    closed = true;
  });
  bindActivityTargets(sessions.target);
  const snapshot = () => {
    revision();
    return {
      ...sessions.counts(),
      ...transfers(),
      progress: sessions.progress(plans()),
      uploadProgress: measuredUploadProgress().slice(0, transfers().uploads),
    };
  };
  return { snapshot, transfers, target: sessions.target };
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
  material?: Material;
  reflections?: boolean;
};

// Shared by all account mounts within this document. A lost acknowledgement
// must not block sign-out, and a late report must not replace a newer one.
let sequence = 0;
let generation = 0;
// Older desktop builds reject the entire report on an unknown field.
let supportsProgress = false;
let supportsMaterial = false;
export function createDesktopReporter() {
  return createActivityReporter<Report>(
    (payload) =>
      emitTo({ kind: 'App' }, 'rox-desktop-activity', {
        ...payload,
        generation,
        sequence: ++sequence,
      }),
    (payload) => !payload.connected,
    'desktop-activity'
  );
}

// Windows and Linux learn the system motion preference from the webview.
// A login page has no account snapshot. Sending a synthetic disconnect would
// revoke pending menu navigation or acknowledge the wrong generation.
export function observeGuestMotion() {
  if (getCurrentWebviewWindow().label !== 'main') return;
  const media = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  const sync = () =>
    fireAndForget(
      emitTo({ kind: 'App' }, 'rox-desktop-motion', media?.matches ?? false),
      'desktop-activity'
    );
  media?.addEventListener?.('change', sync);
  onCleanup(() => media?.removeEventListener?.('change', sync));
  sync();
}

export function connectDesktopActivity(options: {
  report: ReturnType<typeof createDesktopReporter>;
  user: string;
  language: Accessor<string>;
  material: Accessor<Material>;
  reflections: Accessor<boolean>;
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
  const { snapshot, transfers, target } = createActivitySnapshot(
    options.user,
    options.subscribeRows
  );
  let locale: 'ru' | 'en' = 'en';

  // Only bounded metadata crosses IPC. An older binary simply has no listener.
  function send(force = false) {
    if (menu !== 'ready' || closed) return;
    const { progress, uploadProgress, ...counts } = snapshot();
    options.report(
      {
        ...counts,
        ...(supportsProgress && progress.length && { progress }),
        ...(supportsProgress && uploadProgress.length && { uploadProgress }),
        ...(supportsMaterial && {
          material: options.material(),
          reflections: options.reflections(),
        }),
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
    options.material();
    options.reflections();
    snapshot();
    schedule();
  });
  media?.addEventListener?.('change', schedule);

  function negotiate(action: unknown) {
    if (
      action &&
      typeof action === 'object' &&
      'generation' in action &&
      typeof action.generation === 'number' &&
      Number.isSafeInteger(action.generation) &&
      action.generation >= generation &&
      action.generation <= 0xffffffff
    ) {
      const progress =
        'supportsProgress' in action && action.supportsProgress === true;
      const material =
        'supportsMaterial' in action && action.supportsMaterial === true;
      const restarted = action.generation !== generation;
      if (
        !restarted &&
        (supportsProgress || !progress) &&
        (supportsMaterial || !material)
      )
        return;
      generation = action.generation;
      supportsProgress = progress || (!restarted && supportsProgress);
      supportsMaterial = material || (!restarted && supportsMaterial);
      // Same generation only needs a new report if the data changed.
      send(restarted);
    }
  }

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
          options.open('agents', transfers, () => target(action));
        } else {
          negotiate(action);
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
