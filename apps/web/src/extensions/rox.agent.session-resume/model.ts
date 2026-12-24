// Client-side model for `rox.agent.session-resume`.

import type { Host } from '@rox-one/extension-sdk';

export type ResumeStatus =
  | 'awaiting-decision'
  | 'queued'
  | 'resuming'
  | 'resumed'
  | 'failed'
  | 'paused'
  | 'cancelled'
  | 'backoff'
  | 'quota-wait';

export interface ResumeMarkerView {
  readonly sessionId: string;
  readonly title: string;
  readonly turnActionId: string;
  readonly attempts: number;
  readonly status: ResumeStatus;
  readonly errorCode?: string | null;
  readonly errorDetail?: string | null;
  readonly nextRetryAtMs?: number | null;
  readonly backoffMs?: number | null;
  readonly quotaLimited?: boolean;
  readonly updatedAtMs?: number;
}

export interface ResumeStatusResult {
  readonly items: readonly ResumeMarkerView[];
}

export interface QueueControlState {
  readonly paused: boolean;
  readonly baseBackoffMs: number;
  readonly maxBackoffMs: number;
  readonly quotaResetAtMs: number | null;
  readonly updatedAtMs: number;
}

export const QUEUE_CONTROL_KEY = 'control/queue';

export const DEFAULT_QUEUE_CONTROL: QueueControlState = {
  paused: false,
  baseBackoffMs: 5_000,
  maxBackoffMs: 300_000,
  quotaResetAtMs: null,
  updatedAtMs: 0,
};

export function isValidConcurrency(n: number): boolean {
  return Number.isInteger(n) && n >= 1 && n <= 4;
}

export function computeExponentialBackoffMs(
  attempts: number,
  baseMs = DEFAULT_QUEUE_CONTROL.baseBackoffMs,
  maxMs = DEFAULT_QUEUE_CONTROL.maxBackoffMs
): number {
  const safeBase = Math.max(1_000, Math.min(60_000, Math.round(baseMs)));
  const safeMax = Math.max(safeBase, Math.min(600_000, Math.round(maxMs)));
  const exponent = Math.max(0, Math.min(10, Math.floor(attempts) - 1));
  return Math.min(safeMax, safeBase * 2 ** exponent);
}

export function isQuotaError(
  errorCode?: string | null,
  errorDetail?: string | null
): boolean {
  const text = `${errorCode ?? ''} ${errorDetail ?? ''}`.toLowerCase();
  return (
    text.includes('quota') ||
    text.includes('rate_limit') ||
    text.includes('rate limit') ||
    text.includes('resource_exhausted') ||
    text.includes('429')
  );
}

export function formatWaitDuration(targetMs: number, nowMs: number): string {
  const remainingSec = Math.max(0, Math.ceil((targetMs - nowMs) / 1000));
  if (remainingSec < 60) return `${remainingSec}s`;
  const mins = Math.floor(remainingSec / 60);
  const secs = remainingSec % 60;
  return `${mins}m ${String(secs).padStart(2, '0')}s`;
}

export async function loadQueueControl(host: Host): Promise<QueueControlState> {
  const rec =
    await host.storage.get<Partial<QueueControlState>>(QUEUE_CONTROL_KEY);
  if (!rec?.value || typeof rec.value !== 'object') {
    return { ...DEFAULT_QUEUE_CONTROL };
  }
  const baseBackoffMs =
    typeof rec.value.baseBackoffMs === 'number' &&
    Number.isFinite(rec.value.baseBackoffMs)
      ? Math.max(1_000, Math.min(60_000, rec.value.baseBackoffMs))
      : DEFAULT_QUEUE_CONTROL.baseBackoffMs;
  const maxBackoffMs =
    typeof rec.value.maxBackoffMs === 'number' &&
    Number.isFinite(rec.value.maxBackoffMs)
      ? Math.max(baseBackoffMs, Math.min(600_000, rec.value.maxBackoffMs))
      : DEFAULT_QUEUE_CONTROL.maxBackoffMs;
  return {
    paused: Boolean(rec.value.paused),
    baseBackoffMs,
    maxBackoffMs,
    quotaResetAtMs:
      typeof rec.value.quotaResetAtMs === 'number' &&
      Number.isFinite(rec.value.quotaResetAtMs)
        ? rec.value.quotaResetAtMs
        : null,
    updatedAtMs:
      typeof rec.value.updatedAtMs === 'number' ? rec.value.updatedAtMs : 0,
  };
}

export async function saveQueueControl(
  host: Host,
  patch: Partial<QueueControlState>
): Promise<QueueControlState> {
  const current = await loadQueueControl(host);
  const baseBackoffMs =
    patch.baseBackoffMs !== undefined
      ? Math.max(1_000, Math.min(60_000, Math.round(patch.baseBackoffMs)))
      : current.baseBackoffMs;
  const maxBackoffMs =
    patch.maxBackoffMs !== undefined
      ? Math.max(
          baseBackoffMs,
          Math.min(600_000, Math.round(patch.maxBackoffMs))
        )
      : Math.max(baseBackoffMs, current.maxBackoffMs);
  const next: QueueControlState = {
    paused: patch.paused ?? current.paused,
    baseBackoffMs,
    maxBackoffMs,
    quotaResetAtMs:
      patch.quotaResetAtMs !== undefined
        ? patch.quotaResetAtMs
        : current.quotaResetAtMs,
    updatedAtMs: Date.now(),
  };
  await host.storage.set(QUEUE_CONTROL_KEY, next);
  return next;
}

export async function loadMarkers(host: Host): Promise<ResumeMarkerView[]> {
  const keys = await host.storage.list({ prefix: 'marker/', limit: 100 });
  const items: ResumeMarkerView[] = [];
  for (const key of keys) {
    const rec = await host.storage.get<ResumeMarkerView>(key);
    if (rec?.value) items.push(rec.value);
  }
  return items;
}

export async function confirmResume(
  host: Host,
  sessionIds: readonly string[]
): Promise<void> {
  for (const sid of sessionIds) {
    const rec = await host.storage.get<ResumeMarkerView>(`marker/${sid}`);
    if (!rec?.value || rec.value.status !== 'awaiting-decision') continue;
    await host.storage.set(
      `marker/${sid}`,
      {
        ...rec.value,
        status: 'queued',
        nextRetryAtMs: null,
        updatedAtMs: Date.now(),
      },
      { ifRevision: rec.revision }
    );
    await host.storage.set(`queue/${sid}`, {
      sessionId: sid,
      turnActionId: rec.value.turnActionId,
      manual: true,
    });
  }
}

export async function dismissResume(
  host: Host,
  sessionIds: readonly string[]
): Promise<void> {
  for (const sid of sessionIds) {
    await host.storage.delete(`marker/${sid}`);
    await host.storage.delete(`queue/${sid}`);
  }
}

export async function pauseSessionMarker(
  host: Host,
  sessionId: string
): Promise<void> {
  const rec = await host.storage.get<ResumeMarkerView>(`marker/${sessionId}`);
  if (!rec?.value) return;
  await host.storage.delete(`queue/${sessionId}`);
  await host.storage.set(
    `marker/${sessionId}`,
    {
      ...rec.value,
      status: 'paused',
      updatedAtMs: Date.now(),
    },
    { ifRevision: rec.revision }
  );
}

export async function cancelSessionMarker(
  host: Host,
  sessionId: string
): Promise<void> {
  const rec = await host.storage.get<ResumeMarkerView>(`marker/${sessionId}`);
  if (!rec?.value) return;
  await host.storage.delete(`queue/${sessionId}`);
  await host.storage.set(
    `marker/${sessionId}`,
    {
      ...rec.value,
      status: 'cancelled',
      nextRetryAtMs: null,
      updatedAtMs: Date.now(),
    },
    { ifRevision: rec.revision }
  );
}

export async function retryNowMarker(
  host: Host,
  sessionId: string
): Promise<void> {
  const rec = await host.storage.get<ResumeMarkerView>(`marker/${sessionId}`);
  if (!rec?.value) return;
  await host.storage.set(
    `marker/${sessionId}`,
    {
      ...rec.value,
      status: 'queued',
      nextRetryAtMs: null,
      backoffMs: null,
      updatedAtMs: Date.now(),
    },
    { ifRevision: rec.revision }
  );
  await host.storage.set(`queue/${sessionId}`, {
    sessionId,
    turnActionId: rec.value.turnActionId,
    manual: true,
    retryRequestedAtMs: Date.now(),
  });
}
