// Client-side model for `rox.provider-pi`.

import type { Host } from '@rox-one/extension-sdk';

export type CompactionStrategy = 'auto' | 'manual' | 'preserve-recent';

export interface MessageEditRevision {
  readonly messageId: string;
  readonly revision: number;
  readonly summary: string;
  readonly editedAt: string;
}

export interface PiCompactionSnapshot {
  readonly tokensBefore: number;
  readonly tokensAfter: number;
  readonly lastRunAt: string | null;
}

export interface PiSessionState {
  readonly sessionId: string;
  readonly runtimeConnected: boolean;
  readonly paused: boolean;
  readonly edits: readonly MessageEditRevision[];
  readonly compaction: PiCompactionSnapshot;
}

export const COMPACTION_STRATEGIES: readonly CompactionStrategy[] = [
  'auto',
  'manual',
  'preserve-recent',
];

export function isValidPiExecutable(path: string): boolean {
  const trimmed = path.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return false;
  if (/[\0\r\n]/.test(trimmed)) return false;
  const base = trimmed.split(/[\\/]/).pop() ?? '';
  return base === 'pi' || base === 'pi.exe';
}

export function isCompactionStrategy(raw: string): raw is CompactionStrategy {
  return raw === 'auto' || raw === 'manual' || raw === 'preserve-recent';
}

export function compactionSavingsPercent(
  snapshot: PiCompactionSnapshot
): number | null {
  if (snapshot.tokensBefore <= 0) return null;
  const saved = Math.max(0, snapshot.tokensBefore - snapshot.tokensAfter);
  return Math.round((saved / snapshot.tokensBefore) * 100);
}

export function defaultPiState(sessionId: string): PiSessionState {
  return {
    sessionId,
    runtimeConnected: false,
    paused: false,
    edits: [],
    compaction: {
      tokensBefore: 0,
      tokensAfter: 0,
      lastRunAt: null,
    },
  };
}

export async function loadPiState(
  host: Host,
  sessionId: string
): Promise<PiSessionState> {
  const stored = await host.storage.get<PiSessionState>(
    `session/${sessionId}/state`
  );
  if (!stored?.value) return defaultPiState(sessionId);
  return {
    ...defaultPiState(sessionId),
    ...stored.value,
    sessionId,
  };
}

export async function requestPiCompaction(
  host: Host,
  sessionId: string,
  strategy: CompactionStrategy
): Promise<void> {
  await host.storage.set(`control/${sessionId}/compact`, {
    strategy,
    requestedAt: Date.now(),
  });
}

export async function requestPiPause(
  host: Host,
  sessionId: string,
  paused: boolean
): Promise<void> {
  await host.storage.set(`control/${sessionId}/pause`, {
    paused,
    updatedAt: Date.now(),
  });
}

export async function requestPiCancel(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`control/${sessionId}/cancel`, {
    requestedAt: Date.now(),
  });
}
