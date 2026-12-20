import { err, ok } from 'neverthrow';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createExtensionsClient, type ExtensionRequest } from './client';
import {
  fetchEffectiveSet,
  joinEffectiveSet,
  selectedPersonalProfile,
} from './effective-set';
import {
  EXTENSIONS_EFFECTIVE_CHANNEL,
  invalidateExtensionState,
  subscribeExtensionsEffectiveBroadcast,
} from './queries';
import type { InstallHealthDto, PermissionDto, ProfileDto } from './types';

function profile(
  over: Partial<ProfileDto> & Pick<ProfileDto, 'profileId' | 'kind'>
): ProfileDto {
  return {
    teamId: null,
    name: over.profileId,
    isDefault: false,
    selected: false,
    canManage: true,
    revision: 1,
    installs: 0,
    ...over,
  };
}

function install(
  over: Partial<InstallHealthDto> & Pick<InstallHealthDto, 'packageId'>
): InstallHealthDto {
  return {
    installId: `i-${over.packageId}`,
    state: 'installed',
    enabled: true,
    restartPending: 'none',
    activeVersion: '1.0.0',
    previousVersion: null,
    status: 'ok',
    lastOperation: null,
    lastError: null,
    registrations: {
      agentTools: 0,
      serverEventHandlers: 0,
      backgroundTasks: 0,
      executorAdapters: 0,
    },
    leases: { active: 0, cleanupDue: 0 },
    ...over,
  };
}

function grant(installId: string, capability: string): PermissionDto {
  return {
    installId,
    packageId: '',
    capability,
    scope: 'team',
    audience: 'team',
    grantedForVersion: '1.0.0',
    grantedAt: '2026-12-11T00:00:00Z',
    expiresAt: null,
  };
}

const PERSONAL = profile({
  profileId: 'p-me',
  kind: 'personal',
  selected: true,
});
const OTHER = profile({
  profileId: 'p-old',
  kind: 'personal',
  isDefault: true,
});
const TEAM = profile({ profileId: 'p-team', kind: 'team', teamId: 'team-1' });

describe('effective set from profiles, diagnostics and permissions', () => {
  it('takes the selected personal profile before the default one', () => {
    expect(selectedPersonalProfile([OTHER, PERSONAL])?.profileId).toBe('p-me');
    expect(selectedPersonalProfile([OTHER])?.profileId).toBe('p-old');
    expect(selectedPersonalProfile([TEAM])).toBeUndefined();
  });

  it('joins team and personal installs; the team install wins a duplicate', () => {
    const set = joinEffectiveSet(
      'u1',
      [PERSONAL, TEAM],
      [
        {
          profile: PERSONAL,
          health: [
            install({
              packageId: 'rox.team-tasks',
              installId: 'mine',
              activeVersion: '1.1.0',
            }),
            install({ packageId: 'rox.work-progress' }),
          ],
          grants: [grant('mine', 'tasks.write')],
        },
        {
          profile: TEAM,
          health: [install({ packageId: 'rox.team-tasks', installId: 'team' })],
          grants: [grant('team', 'tasks.read')],
        },
      ]
    );
    expect(set?.identity).toEqual({
      userId: 'u1',
      teamId: 'team-1',
      profileId: 'p-me',
    });
    expect(set?.packages).toEqual([
      {
        id: 'rox.team-tasks',
        version: '1.0.0',
        installId: 'team',
        grantedCapabilities: ['tasks.read'],
      },
      {
        id: 'rox.work-progress',
        version: '1.0.0',
        installId: 'i-rox.work-progress',
        grantedCapabilities: [],
      },
    ]);
  });

  it('leaves out disabled, removed, unhealthy-state and version-less installs', () => {
    const set = joinEffectiveSet(
      'u1',
      [PERSONAL],
      [
        {
          profile: PERSONAL,
          health: [
            install({ packageId: 'a.off', enabled: false }),
            install({ packageId: 'a.gone', state: 'removed' }),
            install({ packageId: 'a.stuck', state: 'needs_attention' }),
            install({ packageId: 'a.none', activeVersion: null }),
          ],
          grants: [],
        },
      ]
    );
    expect(set?.packages).toEqual([]);
  });

  it('has no set without a personal profile', () => {
    expect(joinEffectiveSet('u1', [TEAM], [])).toBeUndefined();
  });
});

describe('fetchEffectiveSet', () => {
  it('uses GET /effective directly when the route exists', async () => {
    const sent: ExtensionRequest[] = [];
    const client = createExtensionsClient(async (request) => {
      sent.push(request);
      return ok({
        identity: {
          userId: 'u1',
          teamId: 'team-1',
          profileId: 'p-me',
        },
        packages: [
          {
            id: 'rox.work-progress',
            version: '0.1.0',
            installId: 'i-wp',
            profileId: 'p-me',
            grantedCapabilities: ['sessions.read'],
            enabledParts: ['reports', 'board'],
          },
          {
            id: 'rox.team-tasks',
            version: '0.1.0',
            installId: 'i-tt',
            profileId: 'p-team',
            grantedCapabilities: ['tasks.read', 'tasks.write'],
          },
        ],
      });
    });
    const set = await fetchEffectiveSet(client, 'u1');
    expect(sent.map((r) => r.path)).toEqual(['/effective']);
    expect(set.identity).toEqual({
      userId: 'u1',
      teamId: 'team-1',
      profileId: 'p-me',
    });
    expect(set.packages.map((p) => p.id)).toEqual([
      'rox.team-tasks',
      'rox.work-progress',
    ]);
    expect(set.packages[0]?.enabledParts).toBeUndefined();
    expect(set.packages[1]?.enabledParts).toEqual(['board', 'reports']);
  });

  it('falls back to profiles + diagnostics + permissions on 404', async () => {
    const sent: ExtensionRequest[] = [];
    const client = createExtensionsClient(async (request) => {
      sent.push(request);
      if (request.path === '/effective')
        return err({ code: 'not_found', status: 404 });
      if (request.path === '/profiles') return ok([PERSONAL]);
      if (request.path === '/profiles/p-me/diagnostics') {
        return ok([
          install({ packageId: 'rox.team-tasks', installId: 'mine' }),
        ]);
      }
      if (request.path === '/profiles/p-me/permissions') {
        return ok([grant('mine', 'tasks.read')]);
      }
      return err({ code: 'not_found', status: 404 });
    });
    const set = await fetchEffectiveSet(client, 'u1');
    expect(sent.map((r) => r.path)).toEqual([
      '/effective',
      '/profiles',
      '/profiles/p-me/diagnostics',
      '/profiles/p-me/permissions',
    ]);
    expect(set.packages).toEqual([
      {
        id: 'rox.team-tasks',
        version: '1.0.0',
        installId: 'mine',
        grantedCapabilities: ['tasks.read'],
      },
    ]);
  });

  it('propagates non-404 errors without falling back', async () => {
    const sent: ExtensionRequest[] = [];
    const client = createExtensionsClient(async (request) => {
      sent.push(request);
      return err({ code: 'unreachable', status: 503 });
    });
    await expect(fetchEffectiveSet(client, 'u1')).rejects.toEqual({
      code: 'unreachable',
      status: 503,
    });
    expect(sent.map((r) => r.path)).toEqual(['/effective']);
  });
});

describe('cross-tab BroadcastChannel synchronization', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('broadcasts invalidation on rox:extensions-effective and stops delivering after dispose', async () => {
    expect(EXTENSIONS_EFFECTIVE_CHANNEL).toBe('rox:extensions-effective');
    const received = vi.fn();
    const dispose = subscribeExtensionsEffectiveBroadcast(received);

    await invalidateExtensionState();
    await vi.waitFor(() => expect(received).toHaveBeenCalledTimes(1));

    // Local non-broadcast invalidation (used on incoming BroadcastChannel events) does not echo.
    await invalidateExtensionState({ broadcast: false });
    expect(received).toHaveBeenCalledTimes(1);

    dispose();
    await invalidateExtensionState();
    expect(received).toHaveBeenCalledTimes(1);
  });

  it('degrades safely when BroadcastChannel is undefined', async () => {
    vi.stubGlobal('BroadcastChannel', undefined);
    const dispose = subscribeExtensionsEffectiveBroadcast(() => {});
    await expect(invalidateExtensionState()).resolves.toBeDefined();
    expect(() => dispose()).not.toThrow();
  });
});
