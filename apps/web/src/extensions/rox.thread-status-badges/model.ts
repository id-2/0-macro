// Status mapping and toggle helpers for `rox.thread-status-badges`.

import type { Host } from '@rox-one/extension-sdk';

export type ThreadBadgeStatus =
  | 'needs-you'
  | 'blocked'
  | 'waiting-dep'
  | 'running'
  | 'done';

export const ALL_THREAD_BADGE_STATUSES: readonly ThreadBadgeStatus[] = [
  'needs-you',
  'blocked',
  'waiting-dep',
  'running',
  'done',
];

export const BADGE_SETTING_KEYS: Readonly<Record<ThreadBadgeStatus, string>> = {
  'needs-you': 'show-needs-you',
  blocked: 'show-blocked',
  'waiting-dep': 'show-waiting-dep',
  running: 'show-running',
  done: 'show-done',
};

export function normalizeThreadStatus(raw: string): ThreadBadgeStatus | null {
  const lower = raw.trim().toLowerCase();
  switch (lower) {
    case 'needs-you':
    case 'needs_you':
    case 'waiting':
    case 'attention':
    case 'pending_approval':
      return 'needs-you';
    case 'blocked':
    case 'failed':
    case 'error':
      return 'blocked';
    case 'waiting-dep':
    case 'waiting_dep':
    case 'queued':
    case 'deferred':
      return 'waiting-dep';
    case 'running':
    case 'working':
    case 'active':
    case 'in_progress':
      return 'running';
    case 'done':
    case 'completed':
    case 'closed':
    case 'idle':
      return 'done';
    default:
      return null;
  }
}

export function isStatusVisible(
  host: Host,
  status: ThreadBadgeStatus
): boolean {
  const key = BADGE_SETTING_KEYS[status];
  try {
    const val = host.settings.get<boolean>(key);
    return typeof val === 'boolean' ? val : true;
  } catch {
    return true;
  }
}

export function statusBadgeVariant(
  status: ThreadBadgeStatus
): 'outline' | 'success' | 'default' {
  if (status === 'done') return 'success';
  if (status === 'needs-you' || status === 'blocked') return 'default';
  return 'outline';
}

export function statusLabelKey(status: ThreadBadgeStatus): string {
  switch (status) {
    case 'needs-you':
      return 'status_needs_you';
    case 'blocked':
      return 'status_blocked';
    case 'waiting-dep':
      return 'status_waiting_dep';
    case 'running':
      return 'status_running';
    case 'done':
      return 'status_done';
  }
}
