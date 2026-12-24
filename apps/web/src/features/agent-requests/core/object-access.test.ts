import { describe, expect, it } from 'vitest';
import {
  decodeAnswerStatus,
  decodeObjectAccessRequests,
  fragmentLabel,
} from './object-access';

const row = (overrides: Record<string, unknown> = {}) => ({
  id: 'r1',
  agentId: 'agent-1',
  objectKind: 'email_message',
  objectId: 'm1',
  level: 'read_fragment',
  fragment: { part: 'attachment', attachment_id: 'a1' },
  externalModel: false,
  taskId: 't1',
  reason: 'Quote the invoice total',
  status: 'open',
  createdAt: '2026-12-22T00:00:00Z',
  expiresAt: '2026-12-23T00:00:00Z',
  ...overrides,
});

describe('decodeObjectAccessRequests', () => {
  it('reads the server shape, including snake_case selector fields', () => {
    expect(decodeObjectAccessRequests([row()])).toEqual([
      {
        id: 'r1',
        agentId: 'agent-1',
        objectKind: 'email_message',
        objectId: 'm1',
        level: 'read_fragment',
        fragment: { part: 'attachment', attachmentId: 'a1' },
        externalModel: false,
        taskId: 't1',
        reason: 'Quote the invoice total',
        expiresAt: '2026-12-23T00:00:00Z',
      },
    ]);
  });

  it('drops rows that are not open or whose fragment does not match the level', () => {
    expect(
      decodeObjectAccessRequests([
        row({ status: 'approved' }),
        row({ level: 'read_content' }),
        row({ fragment: null }),
        row({ objectKind: 'task' }),
        row({ fragment: { part: 'subject' } }),
      ])
    ).toEqual([]);
    expect(decodeObjectAccessRequests({})).toEqual([]);
  });

  it('labels document ranges with their offsets', () => {
    const [request] = decodeObjectAccessRequests([
      row({
        objectKind: 'document',
        fragment: { range: { start: 3, end: 9 } },
      }),
    ]);
    expect(request && fragmentLabel(request.fragment!)).toEqual({
      key: 'fragmentRange',
      values: { start: 3, end: 9 },
    });
  });
});

describe('decodeAnswerStatus', () => {
  it('accepts only an answer to the request that was asked about', () => {
    expect(decodeAnswerStatus(row({ status: 'approved' }), 'r1')).toEqual({
      status: 'approved',
    });
    expect(decodeAnswerStatus(row({ status: 'approved' }), 'r2')).toBe(
      undefined
    );
    expect(decodeAnswerStatus(row({ status: 'open' }), 'r1')).toBe(undefined);
  });
});
