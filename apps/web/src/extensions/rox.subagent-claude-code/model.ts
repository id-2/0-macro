// Client-side model for `rox.subagent-claude-code`.

import type { Host } from '@rox-one/extension-sdk';

export interface StreamEventView {
  readonly seq: number;
  readonly kind: 'init' | 'message' | 'tool' | 'approval' | 'result' | 'status';
  readonly text: string;
  readonly phase?: string | null;
  readonly atMs?: number;
}

export interface ApprovalActionView {
  readonly requestId: string;
  readonly toolName: string;
  readonly summary: string;
  readonly risk?: 'low' | 'medium' | 'high';
  readonly status: 'pending' | 'approved' | 'denied';
}

export interface DelegationView {
  readonly delegationId: string;
  readonly actingSessionId?: string;
  readonly product: string;
  readonly pid?: number | null;
  readonly stopReason: 'running' | 'completed' | 'error' | 'aborted';
  readonly answer?: string | null;
  readonly diagnostic?: string | null;
  readonly paused?: boolean;
  readonly streamEvents?: readonly StreamEventView[];
  readonly pendingApproval?: ApprovalActionView | null;
}

export const MAX_STREAM_EVENTS = 200;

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

export async function loadStreamEvents(
  host: Host,
  delegationId: string
): Promise<StreamEventView[]> {
  const rec = await host.storage.get<StreamEventView[]>(
    `stream/${delegationId}`
  );
  if (!rec || !Array.isArray(rec.value)) return [];
  return rec.value.slice(-MAX_STREAM_EVENTS);
}

export async function requestCancelDelegation(
  host: Host,
  delegationId: string
): Promise<void> {
  await host.storage.set(`cancel/${delegationId}`, { requestedAt: Date.now() });
}

export async function requestPauseDelegation(
  host: Host,
  delegationId: string,
  paused: boolean
): Promise<void> {
  await host.storage.set(`control/${delegationId}`, {
    paused,
    updatedAt: Date.now(),
  });
}

export async function decideApproval(
  host: Host,
  delegationId: string,
  requestId: string,
  decision: 'approve' | 'deny'
): Promise<'approved' | 'denied'> {
  const status = decision === 'approve' ? 'approved' : 'denied';
  await host.storage.set(`approval/${delegationId}/${requestId}`, {
    delegationId,
    requestId,
    status,
    decidedAt: Date.now(),
  });
  return status;
}
