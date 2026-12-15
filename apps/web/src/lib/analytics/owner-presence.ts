/**
 * Owner presence: confirmed visible-app work tied to a verified session.
 *
 * Covers R48/R50 and scenarios AE10/AE17 of the owner-reporting plan:
 *
 * - "Online" means confirmed activity in the visible app within the last
 *   5 minutes on at least one device (`ONLINE_WINDOW_MS`). When observation
 *   is healthy and the window elapsed, the person is "inactive". When the
 *   observation source itself is stale or lost, the answer is "unknown" —
 *   never "inactive", and never the time some card was opened.
 * - Activity is a conscious user act — opening content, editing, sending, a
 *   manual run — while the tab is visible AND the window focused. Excluded:
 *   hidden tabs, background agents and automation, periodic checks, token
 *   refresh, autoplay/autoview, machine API traffic.
 * - Opening an owner-reporting or admin card (AE17) is never activity: call
 *   sites must not route card/view opens into this tracker.
 *
 * There is no network client here on purpose: the tracker batches signals
 * and hands them to an injected `PresenceTransport`, so the server contract
 * (U9 Rust side) and tests can plug in without touching this file.
 */

/** Confirmed visible activity this recent keeps a device online. R48 starter value. */
export const ONLINE_WINDOW_MS = 5 * 60 * 1000;

/**
 * A device whose observation source has not been heard from for this long is
 * lost: its silence proves nothing, so the status becomes `unknown`.
 * R48 starter value; must stay comfortably above the client's batch cadence.
 */
export const SOURCE_STALE_AFTER_MS = 15 * 60 * 1000;

/** Fixed batching window: first queued signal waits this long, the rest join it. */
export const DEFAULT_FLUSH_DEBOUNCE_MS = 10 * 1000;

/** A batch this large is sent immediately instead of waiting out the window. */
export const DEFAULT_MAX_BATCH_SIZE = 20;

/** Conscious user acts that may count as presence. Nothing else may. */
export type PresenceActivityKind =
  | 'open_content'
  | 'edit'
  | 'send'
  | 'manual_run';

/** Aggregated presence of one person across their devices. */
export type OwnerPresenceStatus = 'online' | 'inactive' | 'unknown';

/**
 * One device's observation, as the server holds it. `lastActivityAt` comes
 * only from confirmed visible-app signals; `lastSeenAt` is the source
 * heartbeat (any batch received). Card-open times are never stored here.
 */
export type DeviceObservation = {
  deviceId: string;
  /** ms epoch of the last confirmed visible activity. */
  lastActivityAt: number;
  /** ms epoch the observation source was last heard from. */
  lastSeenAt: number;
};

export type PresenceSnapshot = {
  status: OwnerPresenceStatus;
  /** Devices with confirmed visible activity inside the online window. */
  activeDeviceIds: string[];
};

export type ComputePresenceOptions = {
  onlineWindowMs?: number;
  sourceStaleAfterMs?: number;
};

/**
 * Pure aggregation over per-device observations (R48):
 *
 * - `online` — at least one device with a healthy source and confirmed
 *   visible activity within the last 5 minutes;
 * - `inactive` — at least one healthy source, but no device active inside
 *   the window;
 * - `unknown` — no healthy source at all (nothing observed, or every source
 *   stale/lost), regardless of what stale timestamps say.
 */
export function computePresenceStatus(
  observations: readonly DeviceObservation[],
  now: number,
  options?: ComputePresenceOptions,
): PresenceSnapshot {
  const onlineWindowMs = options?.onlineWindowMs ?? ONLINE_WINDOW_MS;
  const sourceStaleAfterMs = options?.sourceStaleAfterMs ?? SOURCE_STALE_AFTER_MS;
  const healthy = observations.filter(
    (o) => now - o.lastSeenAt <= sourceStaleAfterMs,
  );
  if (healthy.length === 0) return { status: 'unknown', activeDeviceIds: [] };
  const active = healthy.filter((o) => now - o.lastActivityAt <= onlineWindowMs);
  if (active.length > 0) {
    return { status: 'online', activeDeviceIds: active.map((o) => o.deviceId) };
  }
  return { status: 'inactive', activeDeviceIds: [] };
}

/** One confirmed visible-app act, ready for the server. */
export type PresenceSignal = {
  kind: PresenceActivityKind;
  /** ms epoch the act was confirmed. */
  at: number;
  sessionId: string;
  deviceId: string;
};

/**
 * Transport injection point. The server side (U9 Rust owner reporting) owns
 * retries and late-delivery reconciliation; the client sends at most once and
 * never blocks UI on it — throw and the batch is dropped, not retried stale.
 */
export type PresenceTransport = {
  send: (signals: readonly PresenceSignal[]) => void;
};

/**
 * Visibility/focus source. Defaults read the real DOM; tests inject fakes.
 * Deliberately narrow: the tracker never asks "who" or "what", only whether
 * a person could be looking at confirmed work right now.
 */
export type PresenceEnvironment = {
  isVisible: () => boolean;
  isFocused: () => boolean;
};

const defaultEnvironment = (): PresenceEnvironment => ({
  isVisible: () =>
    typeof document !== 'undefined' && document.visibilityState === 'visible',
  isFocused: () =>
    typeof document !== 'undefined' &&
    typeof document.hasFocus === 'function' &&
    document.hasFocus(),
});

export type PresenceReportOptions = {
  /**
   * Set when the act came from a background agent, automation, or any
   * non-human source. Such reports are dropped, never queued.
   */
  agentInitiated?: boolean;
};

export type OwnerPresenceTrackerOptions = {
  /**
   * Verified session id every signal is tied to. Null (or empty) disables
   * recording until a real session is set — nothing is ever sent unattributed.
   */
  sessionId: string | null;
  deviceId: string;
  transport: PresenceTransport;
  environment?: PresenceEnvironment;
  now?: () => number;
  flushDebounceMs?: number;
  maxBatchSize?: number;
};

export type OwnerPresenceTracker = {
  /**
   * Conscious content open (document, thread, task, ...). Do NOT call for
   * owner-reporting/admin card or view opens (AE17) — those are navigation,
   * not confirmed work, and must never make anyone online.
   */
  reportOpenContent: (options?: PresenceReportOptions) => void;
  /** A user edit that was saved or applied. */
  reportEdit: (options?: PresenceReportOptions) => void;
  /** A user send: message, email, share, publish. */
  reportSend: (options?: PresenceReportOptions) => void;
  /** A manual run the user started. */
  reportManualRun: (options?: PresenceReportOptions) => void;
  /**
   * Switch the verified session (sign-in rotation, account switch). The
   * queue belongs to the old session, so it is dropped — never delivered
   * under the new id. Passing null ends recording until the next session.
   */
  setSessionId: (sessionId: string | null) => void;
  /** Sign-out / session end: drop the queue, stop the timer, stop recording. */
  endSession: () => void;
  /** Send the queued batch now, when a session and signals exist. */
  flush: () => void;
  /** Drop everything and stop timers; the tracker is unusable afterwards. */
  dispose: () => void;
  /** Queued signals not yet sent; for tests and diagnostics. */
  pendingCount: () => number;
};

/**
 * Client presence tracker (R50). Records only explicit user acts confirmed
 * while the app is visible and focused; hidden tabs, background agents,
 * periodic checks, token refreshes, autoplay/autoview and machine traffic
 * must never reach the four `report*` methods — and if they do by mistake,
 * the visibility/focus/agent gates still drop them.
 */
export function createOwnerPresenceTracker(
  options: OwnerPresenceTrackerOptions,
): OwnerPresenceTracker {
  let sessionId = options.sessionId;
  let disposed = false;
  const queue: PresenceSignal[] = [];
  let timer: number | null = null;
  const environment = options.environment ?? defaultEnvironment();
  const now = options.now ?? Date.now;
  const flushDebounceMs = options.flushDebounceMs ?? DEFAULT_FLUSH_DEBOUNCE_MS;
  const maxBatchSize = options.maxBatchSize ?? DEFAULT_MAX_BATCH_SIZE;

  const clearTimer = () => {
    if (timer !== null) {
      window.clearTimeout(timer);
      timer = null;
    }
  };

  const flush = () => {
    clearTimer();
    if (queue.length === 0 || disposed || !sessionId) {
      // Unattributed signals are worthless: drop, never send or keep.
      queue.length = 0;
      return;
    }
    const batch = queue.splice(0, queue.length);
    try {
      options.transport.send(batch);
    } catch {
      // Presence must never break the app; the batch is already dequeued.
    }
  };

  const record = (kind: PresenceActivityKind, report?: PresenceReportOptions) => {
    if (disposed || !sessionId) return;
    if (report?.agentInitiated) return;
    let visible = false;
    let focused = false;
    try {
      visible = environment.isVisible();
      focused = environment.isFocused();
    } catch {
      return;
    }
    if (!visible || !focused) return;
    queue.push({ kind, at: now(), sessionId, deviceId: options.deviceId });
    if (queue.length >= maxBatchSize) {
      flush();
      return;
    }
    if (timer === null) {
      timer = window.setTimeout(flush, flushDebounceMs);
    }
  };

  const setSessionId = (next: string | null) => {
    if (next === sessionId) return;
    sessionId = next;
    queue.length = 0;
    clearTimer();
  };

  return {
    reportOpenContent: (report?: PresenceReportOptions) =>
      record('open_content', report),
    reportEdit: (report?: PresenceReportOptions) => record('edit', report),
    reportSend: (report?: PresenceReportOptions) => record('send', report),
    reportManualRun: (report?: PresenceReportOptions) =>
      record('manual_run', report),
    setSessionId,
    endSession: () => setSessionId(null),
    flush,
    dispose: () => {
      disposed = true;
      queue.length = 0;
      clearTimer();
    },
    pendingCount: () => queue.length,
  };
}
