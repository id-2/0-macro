/**
 * Run status of an agent session as the task panel shows it.
 *
 * Adapted from get-bb/bb plugins/tasks/lifecycle/index.ts (MIT,
 * Copyright (c) 2026 Michael Yong): the mapping table and the terminal rule.
 * Rox reports `SessionStatusDto` (`no_messages`, `event:<system event>`,
 * `disconnected`), see crates/agent_session/src/inbound/axum_router.rs:479-490.
 */

export type RunStatus =
  | 'starting'
  | 'working'
  | 'idle'
  | 'completed'
  | 'failed';

const TERMINAL: ReadonlySet<RunStatus> = new Set(['completed', 'failed']);

/** Host snapshot status string to run status. Unknown values read as `working`. */
export function runStatusOf(status: string): RunStatus {
  const phase = status.startsWith('event:')
    ? status.slice('event:'.length)
    : status;
  switch (phase) {
    case 'no_messages':
    case 'booting':
    case 'acp_ready':
      return 'starting';
    case 'turn_finished':
    case 'idle':
      return 'idle';
    case 'closed':
    case 'archived':
      return 'completed';
    case 'disconnected':
    case 'error':
    case 'failed':
      return 'failed';
    default:
      return 'working';
  }
}

/** A terminal status never moves back; equal statuses are no-ops. */
export function nextRunStatus(
  current: RunStatus | undefined,
  incoming: RunStatus
): RunStatus {
  if (current === undefined) return incoming;
  if (current === incoming || TERMINAL.has(current)) return current;
  return incoming;
}
