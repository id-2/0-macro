// Client-side model for `rox.provider-freehand`.

import type { Host } from '@rox-one/extension-sdk';

export type FreehandConnectionState =
  | 'connected'
  | 'detached'
  | 'degraded'
  | 'error';

export type FreehandStreamPhase =
  | 'init'
  | 'message'
  | 'tool'
  | 'status'
  | 'done';

export interface FreehandDiagnosticCheck {
  readonly id: string;
  readonly ok: boolean;
  readonly detailCode: string;
}

export interface FreehandStreamEvent {
  readonly seq: number;
  readonly phase: FreehandStreamPhase;
  readonly summary: string;
  readonly atMs: number;
}

export interface FreehandSessionState {
  readonly sessionId: string;
  readonly connection: FreehandConnectionState;
  readonly protocolVersion: string;
  readonly paused: boolean;
  readonly diagnostics: readonly FreehandDiagnosticCheck[];
  readonly stream: readonly FreehandStreamEvent[];
}

export function isValidFreehandExecutable(path: string): boolean {
  const trimmed = path.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return false;
  if (/[\0\r\n]/.test(trimmed)) return false;
  const base = trimmed.split(/[\\/]/).pop() ?? '';
  return base === 'freehand' || base === 'freehand.exe';
}

export function isValidProtocolVersion(raw: string): boolean {
  return /^[0-9]+(\.[0-9]+){0,2}$/.test(raw.trim());
}

export function clampStreamLimit(raw: number): number {
  if (!Number.isFinite(raw)) return 100;
  return Math.max(10, Math.min(500, Math.round(raw)));
}

export function defaultFreehandState(
  sessionId: string,
  protocolVersion: string
): FreehandSessionState {
  return {
    sessionId,
    connection: 'detached',
    protocolVersion,
    paused: false,
    diagnostics: [],
    stream: [],
  };
}

export async function loadFreehandState(
  host: Host,
  sessionId: string
): Promise<FreehandSessionState> {
  const protocolVersion = String(
    host.settings.get<string>('acp-protocol-version') ?? '1'
  );
  const limit = clampStreamLimit(
    Number(host.settings.get<number>('stream-buffer-limit') ?? 100)
  );
  const stored = await host.storage.get<FreehandSessionState>(
    `session/${sessionId}/state`
  );
  if (!stored?.value) {
    return defaultFreehandState(sessionId, protocolVersion);
  }
  return {
    ...defaultFreehandState(sessionId, protocolVersion),
    ...stored.value,
    sessionId,
    stream: stored.value.stream.slice(-limit),
  };
}

export async function requestFreehandPause(
  host: Host,
  sessionId: string,
  paused: boolean
): Promise<void> {
  await host.storage.set(`control/${sessionId}/pause`, {
    paused,
    updatedAt: Date.now(),
  });
}

export async function requestFreehandCancel(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`control/${sessionId}/cancel`, {
    requestedAt: Date.now(),
  });
}

export async function requestFreehandProbe(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`control/${sessionId}/probe`, {
    requestedAt: Date.now(),
  });
}
