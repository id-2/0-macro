import { describe, expect, it } from 'vitest';
import type { OwnerAuditEvent } from './client';
import { groupJournal } from './journal';

const event = (
  event_id: number,
  fields: Partial<OwnerAuditEvent>
): OwnerAuditEvent => ({
  event_id,
  request_id: `request-${event_id}`,
  occurred_at: `2026-12-01T00:00:0${event_id}Z`,
  phase: 'result',
  operation: 'execute',
  action: 'directory',
  outcome: 'applied',
  ...fields,
});

describe('groupJournal', () => {
  it('joins the check and the execution of one command and keeps every event', () => {
    const entries = groupJournal([
      event(4, { command_id: 'c', outcome: 'applied' }),
      event(3, { command_id: 'c', phase: 'attempt', outcome: 'started' }),
      event(2, { command_id: 'c', operation: 'preview', outcome: 'allowed' }),
      event(1, { request_id: 'r', operation: 'read', action: 'read' }),
    ]);

    expect(entries.map((entry) => [entry.id, entry.outcome])).toEqual([
      ['c', 'applied'],
      ['r', 'applied'],
    ]);
    expect(entries[0].events.map((item) => item.event_id)).toEqual([2, 3, 4]);
  });

  it('does not call an attempt without a result a success', () => {
    const [entry] = groupJournal([
      event(1, { phase: 'attempt', outcome: 'started' }),
    ]);

    expect(entry.outcome).toBe('started');
  });

  it('reports the refused execution, not the check that passed before it', () => {
    const [entry] = groupJournal([
      event(2, { command_id: 'c', outcome: 'conflict' }),
      event(1, { command_id: 'c', operation: 'preview', outcome: 'allowed' }),
    ]);

    expect(entry.outcome).toBe('conflict');
  });
});
