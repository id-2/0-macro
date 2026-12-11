import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import mod, { activeListenerCount } from './index';
import { isValidWorktreeName, sharedWorktreeRegistry } from './model';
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
