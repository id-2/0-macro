import type { MemberUsage } from '@service-auth/generated/schemas/memberUsage';
import { describe, expect, it } from 'vitest';
import { teamUsageTotals } from './team-usage';

const member = (usage: Partial<MemberUsage>): MemberUsage => ({
  userId: 'macro|someone@test.com',
  inputTokens: 1,
  outputTokens: 2,
  cachedTokens: 3,
  agentSessions: 4,
  routineRuns: 5,
  connectedModels: [],
  ...usage,
});

describe('teamUsageTotals', () => {
  it('adds up everyone and counts people with a model of their own', () => {
    const totals = teamUsageTotals([
      member({
        connectedModels: ['claude', 'codex'],
        disk: { usedBytes: 10, quotaBytes: 100, complete: true },
      }),
      member({ disk: null }),
      member({ disk: { usedBytes: 5, quotaBytes: 100, complete: false } }),
    ]);
    expect(totals).toEqual({
      inputTokens: 3,
      outputTokens: 6,
      cachedTokens: 9,
      agentSessions: 12,
      routineRuns: 15,
      people: 3,
      peopleWithModels: 1,
      disk: { usedBytes: 15, quotaBytes: 200, complete: false },
    });
  });

  it('has no disk space when nobody has any yet', () => {
    expect(teamUsageTotals([member({})]).disk).toBeUndefined();
  });
});
