import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import d06Mod from '../rox.git-worktrees/index';
import { sharedWorktreeRegistry } from '../rox.git-worktrees/model';
import d06Manifest from '../rox.git-worktrees/rox-extension.json';
import mod, { activeListenerCount } from './index';
import {
  clearGitLabData,
  formatMrHeader,
  isOpaqueSecretRef,
  mapJobState,
  mrScopeKey,
  parseGitLabMrUrl,
} from './model';
import previousMod from './previous/index';
import previousManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const withD07ServerHandlers = (m: typeof mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    onSessionTurnFinished: async () => {},
    pollMergeRequestStatus: async () => {},
  },
});

const withD06ServerHandlers = (m: typeof d06Mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    toolEnterWorktree: async () => ({}),
    toolExitWorktree: async () => ({}),
    worktreeAdapter: async () => ({}),
  },
});

describe('rox.gitlab-merge-requests', () => {
  beforeEach(() => {
    sharedWorktreeRegistry.reset();
  });

  it('opens MR with CI check mapping and shares the single worktree provider with D06', async () => {
    const d06Host = createTestHost({
      manifest: d06Manifest as unknown as ExtensionManifest,
      module: withD06ServerHandlers(d06Mod),
      granted: [
        'sessions.read',
        'sessions.write',
        'process.launch',
        'files.write',
      ],
    });
    const d07Host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withD07ServerHandlers(mod),
      granted: ['sessions.read', 'network.connect', 'secrets.use'],
    });

    await d06Host.activate();
    await d07Host.activate();

    // CRITICAL: D06 + D07 together register EXACTLY ONE worktree provider.
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);
    expect(sharedWorktreeRegistry.ownerCount('profile-test')).toBe(2);
    expect(d06Host.registrations().executorAdapter).toBe(1);
    expect(d07Host.registrations().executorAdapter).toBe(0);

    const parsed = parseGitLabMrUrl(
      'https://gitlab.com/group/app/-/merge_requests/7'
    )!;
    expect(parsed).toEqual({
      host: 'gitlab.com',
      owner: 'group',
      name: 'app',
      iid: 7,
    });
    expect(formatMrHeader('feature', 'main', parsed.iid)).toBe(
      'feature → main · !7'
    );
    expect(mrScopeKey(parsed)).toBe('gitlab-mr:gitlab.com/group/app!7');
    expect(mapJobState('SUCCESS', false)).toBe('success');
    expect(mapJobState('FAILED', true)).toBe('neutral');
    expect(mapJobState('MANUAL', false)).toBe('pending');
    expect(isOpaqueSecretRef('sec_gitlab_prof1')).toBe(true);

    await d07Host.runObjectAction('open-merge-request', [
      {
        type: 'agent-session',
        id: 'sess-1',
        title: 'https://gitlab.com/group/app/-/merge_requests/7',
      },
    ]);
    await d07Host.runObjectAction('start-session-in-worktree', [
      { type: 'agent-session', id: 'sess-1', title: 'sess-1' },
    ]);

    await d06Host.deactivate();
    // After disabling D06 alone, D07 still holds the single shared provider.
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);

    await d07Host.deactivate();
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(0);
  });

  it('rejects plaintext tokens, unconfigured hosts, and reports revoked permissions in diagnose', async () => {
    expect(isOpaqueSecretRef('glpat-plaintext-token')).toBe(false);

    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withD07ServerHandlers(mod),
      granted: ['sessions.read', 'network.connect', 'secrets.use'],
    });
    await host.activate();

    await host.runObjectAction('open-merge-request', [
      {
        type: 'agent-session',
        id: 'sess-1',
        title: 'https://gitlab.internal.local/group/app/-/merge_requests/7',
      },
    ]);
    const toasts = host.calls().filter((c) => c.method === 'ui.toast');
    expect(toasts.some((t) => t.args[0] === 'error_host_not_configured')).toBe(
      true
    );

    const fakeHost = {
      permissions: { has: () => false, onChange: () => () => {} },
    } as unknown as Parameters<NonNullable<typeof mod.diagnose>>[0];
    const problems = await mod.diagnose!(fakeHost);
    expect(problems).toHaveLength(2);

    await host.deactivate();
  });

  it('cleans up on disable, clears viewed files on delete-data, and supports 0.1.0 rollback', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withD07ServerHandlers(mod),
      granted: ['sessions.read', 'network.connect', 'secrets.use'],
    });
    await host.activate();
    expect(activeListenerCount()).toBe(1);

    const kv = new Map<string, { value: unknown; revision: number }>([
      [
        'gitlab-mr:gitlab.com/group/app!7',
        { value: ['src/auth.ts'], revision: 1 },
      ],
    ]);
    const fakeHost = {
      storage: {
        delete: async (k: string) => {
          kv.delete(k);
        },
        list: async ({ prefix = '' }: { prefix?: string } = {}) =>
          [...kv.keys()].filter((k) => k.startsWith(prefix)),
      },
    } as unknown as Parameters<typeof clearGitLabData>[0];
    await clearGitLabData(fakeHost);
    expect(kv.size).toBe(0);

    await host.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(0);
    for (const count of Object.values(host.registrations())) {
      expect(count).toBe(0);
    }

    // Version 0.1.0 rollback activates and deactivates cleanly.
    const prevHost = createTestHost({
      manifest: previousManifest as unknown as ExtensionManifest,
      module: withD07ServerHandlers(previousMod),
      granted: ['sessions.read', 'network.connect', 'secrets.use'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().panel).toBe(1);
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);
    await prevHost.deactivate();
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(0);
  });
});
