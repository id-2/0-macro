import type { TeamUsage } from '@service-auth/generated/schemas/teamUsage';
import { describe, expect, it } from 'vitest';
import { memberStats, presenceState } from './team-member-activity';

const SAM = 'macro|sam@example.com';
const ALEX = 'macro|alex@example.com';

const usage: TeamUsage = {
  since: '2026-12-01T12:00:00Z',
  until: '2026-12-31T12:00:00Z',
  wholeTeam: true,
  members: [
    {
      userId: SAM,
      inputTokens: 1,
      outputTokens: 2,
      cachedTokens: 3,
      agentSessions: 4,
      routineRuns: 5,
      connectedModels: [],
    },
  ],
};
const retry = () => {};
const stats = (args: Partial<Parameters<typeof memberStats>[0]>) =>
  memberStats({
    memberId: SAM,
    viewerId: SAM,
    viewerIsAdmin: false,
    usage,
    failed: false,
    retry,
    ...args,
  });

describe('memberStats', () => {
  it('keeps statistics to the person and to admins', () => {
    const shown = {
      status: 'ready',
      since: usage.since,
      usage: usage.members[0],
    };
    expect(stats({})).toEqual(shown);
    expect(stats({ viewerId: ALEX, viewerIsAdmin: true })).toEqual(shown);
    expect(stats({ viewerId: ALEX })).toEqual({ status: 'private' });
    expect(stats({ viewerId: undefined })).toEqual({ status: 'private' });
  });

  it('tells loading from a failure that can be retried', () => {
    expect(stats({ usage: undefined })).toEqual({ status: 'loading' });
    expect(stats({ usage: undefined, failed: true })).toEqual({
      status: 'error',
      retry,
    });
  });

  it('keeps what is known when a later refresh fails', () => {
    expect(stats({ failed: true }).status).toBe('ready');
  });

  it('shows no figures for someone the server left out', () => {
    expect(stats({ memberId: ALEX, viewerIsAdmin: true })).toEqual({
      status: 'private',
    });
  });
});

describe('presenceState', () => {
  it('prefers being online to any earlier time', () => {
    expect(
      presenceState({ online: true, lastSeenAt: '2026-12-01T10:00:00Z' })
    ).toEqual({ kind: 'online' });
  });

  it('tells never seen from seen before', () => {
    expect(presenceState({ online: false })).toEqual({ kind: 'neverSeen' });
    expect(presenceState({ online: false, lastSeenAt: null })).toEqual({
      kind: 'neverSeen',
    });
    expect(
      presenceState({ online: false, lastSeenAt: '2026-12-01T10:00:00Z' })
    ).toEqual({ kind: 'lastSeen', at: new Date('2026-12-01T10:00:00Z') });
  });
});
