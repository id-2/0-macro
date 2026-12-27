import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import {
  addWorktreeToPool,
  isValidBaseRef,
  isValidWorktreeName,
  isValidWorktreeSlug,
  pruneWorktreeFromPool,
  sharedWorktreeRegistry,
  switchActiveWorktree,
  type WorktreePoolEntry,
} from './model';
import previousMod from './previous/index';
import previousManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const withServerHandlers = (m: typeof mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    toolEnterWorktree: async () => ({
      path: '.agents/worktrees/fix-login-retry',
      branch: 'fix-login-retry',
      repositoryRoot: '/repo',
      created: true,
    }),
    toolExitWorktree: async () => ({
      path: '.agents/worktrees/fix-login-retry',
      branch: 'fix-login-retry',
      repositoryRoot: '/repo',
    }),
    worktreeAdapter: async () => ({}),
  },
});

describe('rox.git-worktrees', () => {
  beforeEach(() => {
    sharedWorktreeRegistry.reset();
  });

  it('registers enter/exit worktree tools and single shared worktree provider', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: [
        'sessions.read',
        'sessions.write',
        'process.launch',
        'files.write',
      ],
    });
    await host.activate();
    expect(host.registrations().agentTool).toBe(2);
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().executorAdapter).toBe(1);
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);

    const res = await host.callAgentTool('enter-worktree', {
      name: 'fix-login-retry',
    });
    expect(res).toMatchObject({ branch: 'fix-login-retry', created: true });
    await host.deactivate();
  });

  it('rejects traversal names and reports missing permissions in diagnose', async () => {
    expect(isValidWorktreeName('fix-login-retry')).toBe(true);
    expect(isValidWorktreeName('../outside')).toBe(false);
    expect(isValidWorktreeName('-bad')).toBe(false);

    const fakeHost = {
      permissions: { has: () => false, onChange: () => () => {} },
    } as unknown as Parameters<NonNullable<typeof mod.diagnose>>[0];
    const problems = await mod.diagnose!(fakeHost);
    expect(problems).toHaveLength(2);
  });

  it('validates roxd slugs/refs and manages warm pool switch/prune safely', () => {
    expect(isValidWorktreeSlug('fix-login-retry')).toBe(true);
    expect(isValidWorktreeSlug('Bad_Name')).toBe(false);
    expect(isValidWorktreeSlug('-leading')).toBe(false);
    expect(isValidBaseRef('main')).toBe(true);
    expect(isValidBaseRef('--option')).toBe(false);
    expect(isValidBaseRef('a..b')).toBe(false);

    const base: WorktreePoolEntry = {
      name: 'feat-a',
      path: '.agents/worktrees/feat-a',
      head: 'abc123def456',
      branch: 'feat-a',
      repositoryRoot: '/repo',
      status: 'warm',
      createdAtMs: 1,
    };
    const dirty: WorktreePoolEntry = {
      ...base,
      name: 'feat-b',
      path: '.agents/worktrees/feat-b',
      branch: 'feat-b',
      status: 'dirty',
    };
    let pool = addWorktreeToPool([], base);
    pool = addWorktreeToPool(pool, dirty);
    pool = switchActiveWorktree(pool, 'feat-a', 'sess-1');
    expect(pool.find((e) => e.name === 'feat-a')?.status).toBe('active');
    expect(pruneWorktreeFromPool(pool, 'feat-b')).toEqual({
      ok: false,
      errorKey: 'error_dirty_worktree',
    });
    const pruned = pruneWorktreeFromPool(pool, 'feat-a');
    expect(pruned.ok).toBe(true);
    if (pruned.ok) {
      expect(pruned.pool.map((e) => e.name)).toEqual(['feat-b']);
    }
  });

  it('shares exactly one worktree provider with D07, cleans up cleanly, and supports 0.1.0 rollback', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: [
        'sessions.read',
        'sessions.write',
        'process.launch',
        'files.write',
      ],
    });
    await host.activate();
    sharedWorktreeRegistry.acquire('profile-test', 'rox.gitlab-merge-requests');
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);
    expect(sharedWorktreeRegistry.ownerCount('profile-test')).toBe(2);

    // Disable D06: 0 tools left, 1 provider remains for D07.
    await host.deactivate();
    expect(activeListenerCount()).toBe(0);
    for (const count of Object.values(host.registrations())) {
      expect(count).toBe(0);
    }
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(1);

    // Release D07: 0 providers left.
    sharedWorktreeRegistry.release('profile-test', 'rox.gitlab-merge-requests');
    expect(sharedWorktreeRegistry.providerCount('profile-test')).toBe(0);

    // Version 0.1.0 rollback activates and deactivates cleanly.
    const prevHost = createTestHost({
      manifest: previousManifest as unknown as ExtensionManifest,
      module: withServerHandlers(previousMod),
      granted: [
        'sessions.read',
        'sessions.write',
        'process.launch',
        'files.write',
      ],
    });
    await prevHost.activate();
    expect(prevHost.registrations().agentTool).toBe(2);
    await prevHost.deactivate();
    expect(prevHost.registrations().agentTool).toBe(0);
  });
});
