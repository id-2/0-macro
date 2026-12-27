import type { OwnerAuditEvent } from './client';

/** Everything the journal recorded for one command or one request. */
export type JournalEntry = {
  id: string;
  /** What was changed or opened: the most specific action of the path. */
  action: string;
  /** How the path ended, or `started` when no result was recorded. */
  outcome: string;
  at: string;
  actor?: string;
  target?: string;
  reason?: string;
  commandId?: string;
  /** Raw events, oldest first. */
  events: OwnerAuditEvent[];
};

/**
 * Joins the events of one path. A change writes a check and an execution under
 * one command id, and each of them an attempt and a result; everything else
 * shares only the request id.
 */
export function groupJournal(
  events: readonly OwnerAuditEvent[]
): JournalEntry[] {
  const paths = new Map<string, OwnerAuditEvent[]>();
  for (const event of events) {
    const key = event.command_id ?? event.request_id;
    const path = paths.get(key);
    if (path) path.push(event);
    else paths.set(key, [event]);
  }
  return [...paths].map(([id, path]) => {
    const ordered = path.toSorted((a, b) => a.event_id - b.event_id);
    const last = ordered[ordered.length - 1];
    const result = ordered.findLast((event) => event.phase === 'result');
    return {
      id,
      action: last.action,
      outcome: (result ?? last).outcome,
      at: last.occurred_at,
      actor: last.actor_account_id,
      target: last.target_id,
      reason: last.reason ?? undefined,
      commandId: last.command_id ?? undefined,
      events: ordered,
    };
  });
}
