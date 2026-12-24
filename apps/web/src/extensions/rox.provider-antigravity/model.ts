// Client-side model for `rox.provider-antigravity`.

import type { Host } from '@rox-one/extension-sdk';

export type ReasoningEffort = 'low' | 'medium' | 'high';
export type QuotaWindowLevel = 'normal' | 'warn' | 'critical' | 'unknown';
export type CompactionState = 'idle' | 'scheduled' | 'compacted' | 'forked';

export interface QuotaWindowSnapshot {
  readonly id: string;
  readonly label: string;
  readonly usedPercent: number | null;
  readonly resetsAt: string | null;
}

export interface CompactionForkStatus {
  readonly state: CompactionState;
  readonly contextUsedTokens: number;
  readonly contextLimitTokens: number;
  readonly lastCompactedAt: string | null;
  readonly forkedFromSessionId: string | null;
  readonly forkCount: number;
}

export interface AntigravitySessionState {
  readonly sessionId: string;
  readonly model: string;
  readonly reasoning: ReasoningEffort;
  readonly runtimeConnected: boolean;
  readonly quotas: readonly QuotaWindowSnapshot[];
  readonly compaction: CompactionForkStatus;
}

export interface ModelOption {
  readonly value: string;
  readonly label: string;
}

export const ANTIGRAVITY_MODELS: readonly ModelOption[] = [
  { value: 'gemini-2.5-pro', label: 'Gemini 2.5 Pro' },
  { value: 'gemini-2.5-flash', label: 'Gemini 2.5 Flash' },
  { value: 'claude-sonnet-4', label: 'Claude Sonnet 4' },
];

export const REASONING_OPTIONS: readonly ReasoningEffort[] = [
  'low',
  'medium',
  'high',
];

export const WARN_THRESHOLD_PCT = 80;
export const CRITICAL_THRESHOLD_PCT = 95;

export function isValidAntigravityExecutable(path: string): boolean {
  const trimmed = path.trim();
  if (trimmed.length === 0 || trimmed.length > 256) return false;
  if (/[\0\r\n]/.test(trimmed)) return false;
  const base = trimmed.split(/[\\/]/).pop() ?? '';
  return (
    base === 'agy' ||
    base === 'agy.exe' ||
    base === 'antigravity' ||
    base === 'antigravity.exe'
  );
}

export function isReasoningEffort(raw: string): raw is ReasoningEffort {
  return raw === 'low' || raw === 'medium' || raw === 'high';
}

export function classifyQuotaLevel(
  usedPercent: number | null
): QuotaWindowLevel {
  if (usedPercent === null || !Number.isFinite(usedPercent)) return 'unknown';
  if (usedPercent >= CRITICAL_THRESHOLD_PCT) return 'critical';
  if (usedPercent >= WARN_THRESHOLD_PCT) return 'warn';
  return 'normal';
}

export function clampFraction(usedPercent: number | null): number | null {
  if (usedPercent === null || !Number.isFinite(usedPercent)) return null;
  return Math.max(0, Math.min(1, usedPercent / 100));
}

export function defaultCompactionStatus(): CompactionForkStatus {
  return {
    state: 'idle',
    contextUsedTokens: 0,
    contextLimitTokens: 200000,
    lastCompactedAt: null,
    forkedFromSessionId: null,
    forkCount: 0,
  };
}

export function defaultSessionState(
  sessionId: string,
  model: string,
  reasoning: ReasoningEffort
): AntigravitySessionState {
  return {
    sessionId,
    model,
    reasoning,
    runtimeConnected: false,
    quotas: [
      { id: 'five-hour', label: '5h', usedPercent: null, resetsAt: null },
      { id: 'weekly', label: '7d', usedPercent: null, resetsAt: null },
    ],
    compaction: defaultCompactionStatus(),
  };
}

export async function loadAntigravityState(
  host: Host,
  sessionId: string
): Promise<AntigravitySessionState> {
  const model = String(host.settings.get<string>('model') ?? 'gemini-2.5-pro');
  const rawReasoning = String(
    host.settings.get<string>('reasoning-effort') ?? 'medium'
  );
  const reasoning: ReasoningEffort = isReasoningEffort(rawReasoning)
    ? rawReasoning
    : 'medium';
  const stored = await host.storage.get<AntigravitySessionState>(
    `session/${sessionId}/state`
  );
  if (stored?.value) {
    return {
      ...defaultSessionState(sessionId, model, reasoning),
      ...stored.value,
      sessionId,
    };
  }
  return defaultSessionState(sessionId, model, reasoning);
}

export async function requestCompaction(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`control/${sessionId}/compact`, {
    requestedAt: Date.now(),
  });
}

export async function requestSessionFork(
  host: Host,
  sessionId: string
): Promise<void> {
  await host.storage.set(`control/${sessionId}/fork`, {
    requestedAt: Date.now(),
  });
}
