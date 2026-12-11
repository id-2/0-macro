// Client-side model for `rox.ralph-loops`.

import type { Host } from '@macro-inc/extension-sdk';

export interface RalphRoundReport {
  readonly status: 'continue' | 'complete' | 'blocked';
  readonly summary: string;
  readonly evidence: readonly string[];
  readonly nextSteps: readonly string[];
  readonly blocker: string;
}

export interface RalphCardResult {
  readonly runId: string;
  readonly actingSessionId?: string;
  readonly agentsStarted: number;
  readonly roundSessionIds?: readonly string[];
  readonly result: {
    readonly status:
      | 'running'
      | 'complete'
      | 'blocked'
      | 'budget-limited'
      | 'aborted'
      | 'round-failed';
    readonly roundsStarted: number;
    readonly report?: RalphRoundReport | null;
  };
}

export function isValidMaxRounds(n: number): boolean {
  return Number.isInteger(n) && n >= 1 && n <= 256;
}

export async function requestStopRun(host: Host, runId: string): Promise<void> {
  await host.storage.set(`stop/${runId}`, { requestedAt: Date.now() });
}

export async function loadSessionRuns(
  host: Host,
  sessionId: string
): Promise<string[]> {
  await host.data.sessions.get(sessionId);
  const idx = await host.storage.get<string[]>(`session/${sessionId}/runs`);
  return Array.isArray(idx?.value) ? idx.value : [];
}
