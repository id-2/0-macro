// Data model and UTC/local schedule validation for `rox.scheduled-send`.

import type { Host } from '@rox-one/extension-sdk';

export const SCHEDULED_QUEUE_STORAGE_KEY = 'scheduled-send.queue.v1';

export type ScheduledStatus = 'pending' | 'sent' | 'cancelled';
export type TimezoneMode = 'utc' | 'local';

export interface ScheduledMessage {
  readonly id: string;
  readonly conversationId: string;
  readonly body: string;
  readonly datePart: string;
  readonly timePart: string;
  readonly timezoneMode: TimezoneMode;
  readonly scheduledForMs: number;
  readonly scheduledForIso: string;
  readonly status: ScheduledStatus;
  readonly createdAtMs: number;
}

export type ValidationResult =
  | { readonly ok: true; readonly scheduledForMs: number; readonly iso: string }
  | { readonly ok: false; readonly reasonKey: string };

const DATE_PATTERN = /^\d{4}-\d{2}-\d{2}$/;
const TIME_PATTERN = /^([01]\d|2[0-3]):([0-5]\d)$/;

export function parseAndValidateSchedule(
  datePart: string,
  timePart: string,
  timezoneMode: TimezoneMode,
  nowMs: number
): ValidationResult {
  const cleanDate = datePart.trim();
  const cleanTime = timePart.trim();
  if (!DATE_PATTERN.test(cleanDate)) {
    return { ok: false, reasonKey: 'error_invalid_date' };
  }
  if (!TIME_PATTERN.test(cleanTime)) {
    return { ok: false, reasonKey: 'error_invalid_time' };
  }
  const [year, month, day] = cleanDate.split('-').map(Number);
  const [hour, minute] = cleanTime.split(':').map(Number);
  let timestampMs: number;
  if (timezoneMode === 'utc') {
    timestampMs = Date.UTC(year, month - 1, day, hour, minute, 0, 0);
    const check = new Date(timestampMs);
    if (
      check.getUTCFullYear() !== year ||
      check.getUTCMonth() !== month - 1 ||
      check.getUTCDate() !== day
    ) {
      return { ok: false, reasonKey: 'error_invalid_date' };
    }
  } else {
    const localDate = new Date(year, month - 1, day, hour, minute, 0, 0);
    if (
      localDate.getFullYear() !== year ||
      localDate.getMonth() !== month - 1 ||
      localDate.getDate() !== day
    ) {
      return { ok: false, reasonKey: 'error_invalid_date' };
    }
    timestampMs = localDate.getTime();
  }
  if (!Number.isFinite(timestampMs)) {
    return { ok: false, reasonKey: 'error_invalid_date' };
  }
  if (timestampMs <= nowMs) {
    return { ok: false, reasonKey: 'error_past_timestamp' };
  }
  return {
    ok: true,
    scheduledForMs: timestampMs,
    iso: new Date(timestampMs).toISOString(),
  };
}

export function defaultFutureDate(nowMs: number): string {
  const tomorrow = new Date(nowMs + 86_400_000);
  const y = tomorrow.getUTCFullYear();
  const m = String(tomorrow.getUTCMonth() + 1).padStart(2, '0');
  const d = String(tomorrow.getUTCDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function scheduleMessage(
  queue: readonly ScheduledMessage[],
  input: {
    readonly conversationId: string;
    readonly body: string;
    readonly datePart: string;
    readonly timePart: string;
    readonly timezoneMode: TimezoneMode;
  },
  nowMs: number
):
  | {
      readonly ok: true;
      readonly queue: ScheduledMessage[];
      readonly item: ScheduledMessage;
    }
  | { readonly ok: false; readonly reasonKey: string } {
  const body = input.body.trim();
  if (!body) return { ok: false, reasonKey: 'error_empty_body' };
  const validation = parseAndValidateSchedule(
    input.datePart,
    input.timePart,
    input.timezoneMode,
    nowMs
  );
  if (!validation.ok) return validation;
  const item: ScheduledMessage = {
    id: `sched-${nowMs}-${queue.length}`,
    conversationId: input.conversationId.trim() || 'default',
    body: body.slice(0, 4000),
    datePart: input.datePart.trim(),
    timePart: input.timePart.trim(),
    timezoneMode: input.timezoneMode,
    scheduledForMs: validation.scheduledForMs,
    scheduledForIso: validation.iso,
    status: 'pending',
    createdAtMs: nowMs,
  };
  return {
    ok: true,
    queue: [item, ...queue].sort((a, b) => a.scheduledForMs - b.scheduledForMs),
    item,
  };
}

export function updateScheduledMessage(
  queue: readonly ScheduledMessage[],
  id: string,
  input: {
    readonly body: string;
    readonly datePart: string;
    readonly timePart: string;
    readonly timezoneMode: TimezoneMode;
  },
  nowMs: number
):
  | { readonly ok: true; readonly queue: ScheduledMessage[] }
  | { readonly ok: false; readonly reasonKey: string } {
  const body = input.body.trim();
  if (!body) return { ok: false, reasonKey: 'error_empty_body' };
  const validation = parseAndValidateSchedule(
    input.datePart,
    input.timePart,
    input.timezoneMode,
    nowMs
  );
  if (!validation.ok) return validation;
  const next = queue
    .map((item) =>
      item.id === id && item.status === 'pending'
        ? {
            ...item,
            body: body.slice(0, 4000),
            datePart: input.datePart.trim(),
            timePart: input.timePart.trim(),
            timezoneMode: input.timezoneMode,
            scheduledForMs: validation.scheduledForMs,
            scheduledForIso: validation.iso,
          }
        : item
    )
    .sort((a, b) => a.scheduledForMs - b.scheduledForMs);
  return { ok: true, queue: next };
}

export function setScheduledStatus(
  queue: readonly ScheduledMessage[],
  id: string,
  status: ScheduledStatus
): ScheduledMessage[] {
  return queue.map((item) => (item.id === id ? { ...item, status } : item));
}

export function collectDueIds(
  queue: readonly ScheduledMessage[],
  nowMs: number
): string[] {
  return queue
    .filter((item) => item.status === 'pending' && item.scheduledForMs <= nowMs)
    .map((item) => item.id);
}

function isScheduledMessage(value: unknown): value is ScheduledMessage {
  if (typeof value !== 'object' || value === null) return false;
  const row = value as Record<string, unknown>;
  return (
    typeof row.id === 'string' &&
    typeof row.conversationId === 'string' &&
    typeof row.body === 'string' &&
    typeof row.datePart === 'string' &&
    typeof row.timePart === 'string' &&
    (row.timezoneMode === 'utc' || row.timezoneMode === 'local') &&
    typeof row.scheduledForMs === 'number' &&
    typeof row.scheduledForIso === 'string' &&
    (row.status === 'pending' ||
      row.status === 'sent' ||
      row.status === 'cancelled') &&
    typeof row.createdAtMs === 'number'
  );
}

export async function loadScheduledQueue(
  host: Host
): Promise<ScheduledMessage[]> {
  try {
    const stored = await host.storage.get<unknown>(SCHEDULED_QUEUE_STORAGE_KEY);
    if (!stored || !Array.isArray(stored.value)) return [];
    return stored.value.filter(isScheduledMessage);
  } catch {
    return [];
  }
}

export async function saveScheduledQueue(
  host: Host,
  queue: readonly ScheduledMessage[]
): Promise<void> {
  await host.storage.set(SCHEDULED_QUEUE_STORAGE_KEY, [...queue]);
}
