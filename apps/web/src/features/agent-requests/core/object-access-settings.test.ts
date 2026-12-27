import { describe, expect, it } from 'vitest';
import {
  decodeDefaults,
  decodeDenials,
  decodeGrants,
  levelOf,
  withLevel,
} from './object-access-settings';

const row = (level: string, externalModel: boolean) => ({
  agentId: 'agent-1',
  objectKind: 'document',
  level,
  externalModel,
});

describe('decodeDefaults', () => {
  it('reads content without an external model as metadata, which is all it opens', () => {
    const levels = decodeDefaults([
      row('read_content', true),
      row('read_content', false),
      row('discover', true),
      row('hidden', false),
    ]).map((set) => set.level);
    expect(levels).toEqual([
      'read_content',
      'read_metadata',
      'discover',
      'hidden',
    ]);
  });

  it('fails on a row it cannot read instead of showing full access', () => {
    expect(() => decodeDefaults([row('someday', true)])).toThrow();
    expect(() => decodeDefaults({})).toThrow();
  });
});

describe('levelOf', () => {
  it('is everything shared until the viewer sets a level for that kind', () => {
    const set = {
      agentId: 'agent-1',
      objectKind: 'document',
      level: 'hidden',
    } as const;
    const defaults = withLevel(
      withLevel([], { ...set, level: 'discover' }),
      set
    );
    expect(defaults).toEqual([set]);
    expect(levelOf(defaults, 'agent-1', 'document')).toBe('hidden');
    expect(levelOf(defaults, 'agent-1', 'email_message')).toBe('read_content');
    expect(levelOf(defaults, 'agent-2', 'document')).toBe('read_content');
  });
});

describe('grants and denials', () => {
  it('drops rows of kinds this version does not know', () => {
    const grant = {
      id: 'g1',
      agentId: 'agent-1',
      objectKind: 'document',
      objectId: 'd1',
      taskId: 't1',
      expiresAt: null,
    };
    const denial = {
      id: 'x1',
      agentId: 'agent-1',
      objectKind: 'email_message',
      objectId: 'm1',
      reason: 'external_model',
      decidedAt: '2026-12-27T00:00:00Z',
    };
    expect(
      decodeGrants([{ ...grant, level: 'read_content' }, { id: 'g2' }])
    ).toEqual([grant]);
    expect(decodeDenials([denial, { ...denial, reason: 'new' }])).toEqual([
      denial,
    ]);
  });
});
