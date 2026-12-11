// Client-side model for `rox.subagent-claude-code`.

import type { Host } from '@macro-inc/extension-sdk';

export interface DelegationView {
  readonly delegationId: string;
  readonly actingSessionId?: string;
  readonly product: string;
  readonly pid?: number | null;
  readonly stopReason: 'running' | 'completed' | 'error' | 'aborted';
  readonly answer?: string | null;
  readonly diagnostic?: string | null;
}

export function isValidClaudeExecutable(path: string): boolean {
  const trimmed = path.trim();
  if (trimmed.length === 0) return false;
  const base = trimmed.split(/[\\/]/).pop() ?? '';
  return base === 'claude' || base === 'claude.exe';
}

export async function loadDelegations(
  host: Host,
  sessionId: string
): Promise<DelegationView[]> {
  await host.data.sessions.get(sessionId);
  const idx = await host.storage.get<string[]>(
    `session/${sessionId}/delegations`
  );
  if (!idx || !Array.isArray(idx.value)) return [];
  const items: DelegationView[] = [];
  for (const id of idx.value) {
    const rec = await host.storage.get<DelegationView>(`delegation/${id}`);
    if (rec?.value) items.push(rec.value);
  }
  return items;
}

export async function requestCancelDelegation(
  host: Host,
  delegationId: string
): Promise<void> {
  await host.storage.set(`cancel/${delegationId}`, { requestedAt: Date.now() });
}
