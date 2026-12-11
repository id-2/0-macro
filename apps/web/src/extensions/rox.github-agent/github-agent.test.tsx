// Web tests for `rox.github-agent` (B04): acceptance, negative, revoke/cleanup, diagnose, rollback.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  type CachedGithubItem,
  deleteAllGithubData,
  formatDiffContext,
  loadAllowedItems,
  revokeRepositoryCache,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { GithubItemsPanel, githubListenerCount } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;

const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter'
  ),
});

function makeFakeHost(
  allowedRepos: string[],
  seeded: Record<string, unknown>,
  perms = [
    'sessions.read',
    'sessions.start',
    'connections.use',
    'network.connect',
  ]
): Host {
  const store = new Map<string, unknown>(Object.entries(seeded));
  return {
    context: {
      packageId: 'rox.github-agent',
      version: '0.1.1',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k) => k,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(key: string) =>
        store.has(key)
          ? { value: store.get(key) as T, revision: 1 }
          : undefined,
      set: async (key, value) => {
        store.set(key, value);
        return { revision: 1 };
      },
      delete: async (key) => {
        store.delete(key);
      },
      list: async (opts) =>
        [...store.keys()]
          .filter((k) => k.startsWith(opts?.prefix ?? ''))
          .sort(),
    },
    permissions: { has: (c) => perms.includes(c), onChange: () => () => {} },
    settings: {
      get: <T,>(k: string) =>
        (k === 'allowed-repos' ? allowedRepos : true) as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.github-agent web (B04)', () => {
  it('success: renders allowed PR items and formats exact diff fragment', async () => {
    const prItem: CachedGithubItem = {
      repo: 'acme/app',
      kind: 'pr',
      number: 7,
      title: 'Harden session token check',
      state: 'open',
      labels: ['security'],
      htmlUrl: 'https://github.com/acme/app/pull/7',
      updatedAt: '2026-12-02T09:00:00Z',
      syncedAt: 1000,
    };
    const host = makeFakeHost(['acme/app'], { 'items/acme/app': [prItem] });
    const panel = render(() => GithubItemsPanel({ host }));
    expect(
      await panel.findByText('Harden session token check', { exact: false })
    ).toBeTruthy();
    panel.unmount();

    const ctx = formatDiffContext({
      repo: 'acme/app',
      number: 7,
      title: prItem.title,
      state: prItem.state,
      filePath: 'src/auth.rs',
      startLine: 10,
      endLine: 13,
      hunk: '+    if tok.expired() { return false; }',
    });
    expect(ctx).toContain('acme/app#7');
    expect(ctx).toContain('src/auth.rs:10-13');
    expect(ctx).toContain('if tok.expired()');
  });

  it('negative: disallowed repo items never appear in search and diagnose flags missing config', async () => {
    const secretItem: CachedGithubItem = {
      repo: 'acme/secret',
      kind: 'issue',
      number: 1,
      title: '<img src=x onerror=alert(1)> Secret leak',
      state: 'open',
      labels: [],
      htmlUrl: 'https://github.com/acme/secret/issues/1',
      updatedAt: '2026-12-02T09:00:00Z',
      syncedAt: 1000,
    };
    const host = makeFakeHost(
      ['acme/app'],
      { 'items/acme/secret': [secretItem] },
      ['sessions.read']
    );
    expect(await loadAllowedItems(host)).toEqual([]);

    const diags = await moduleCurrent.diagnose!(host);
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
    expect(diags.map((d) => d.code)).toContain('github_not_linked');
  });

  it('cleanup: revoke clears cache immediately, disable leaves 0 registrations, delete-data empties store', async () => {
    const host = makeFakeHost(['acme/app'], {
      'items/acme/app': [
        {
          repo: 'acme/app',
          kind: 'pr',
          number: 7,
          title: 'PR',
          state: 'open',
          labels: [],
          htmlUrl: '',
          updatedAt: '',
          syncedAt: 1,
        },
      ],
      'links/acme/app/pr/7': { sessionId: 's1' },
    });
    expect(await revokeRepositoryCache(host, 'acme/app')).toBe(2);
    expect(await loadAllowedItems(host)).toEqual([]);
    expect(await deleteAllGithubData(host)).toBe(0);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      objectAction: 1,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(githubListenerCount()).toBe(0);

    // Rollback 0.1.0 release activates cleanly too.
    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.0');
    expect(manifest.version).toBe('0.1.1');
    await prevHost.deactivate();
  });
});
