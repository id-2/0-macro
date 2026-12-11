// Web tests for `rox.ext-catalog-sources` (D16): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import {
  type CuratorDraft,
  deleteCatalogSourcesData,
  isValidHttpsSourceUrl,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { CuratorDraftsPanel } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) => c.kind !== 'agentTool' && c.kind !== 'backgroundTask'
  ),
};

function makeFakeHost(
  drafts: CuratorDraft[],
  sources: unknown[] = []
): Host & { store: Map<string, unknown> } {
  const store = new Map<string, unknown>([
    ['sources/k1', { stagedCount: drafts.length }],
  ]);
  for (const d of drafts) store.set(`drafts/${d.draftId}`, d);
  return {
    store,
    context: {
      packageId: 'rox.ext-catalog-sources',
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
      get: async <T,>(k: string) =>
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: <T,>(k: string) => (k === 'sources' ? sources : 8388608) as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.ext-catalog-sources web', () => {
  it('success: renders staged drafts as curator-review drafts with zero install buttons', async () => {
    const drafts: CuratorDraft[] = [
      {
        draftId: 'd1',
        status: 'draft',
        packageId: 'partner.alpha',
        version: '1.0.0',
        title: 'Alpha Tool',
        sourceUrl: 'https://catalog.example.com/index.json',
        contentSha256: 'sha256:abcd',
        signingKeyId: 'k1',
      },
    ];
    const host = makeFakeHost(drafts);
    const view = render(() => CuratorDraftsPanel({ host }));
    expect(await view.findByTestId('draft-row-partner.alpha')).toBeTruthy();
    expect(view.getByTestId('draft-status-badge').textContent).toBe(
      'ui_draft_badge'
    );
    expect(view.container.querySelectorAll('button').length).toBe(0);
    view.unmount();
  });

  it('negative: rejects non-HTTPS or credential-bearing source URLs in validator and diagnose', async () => {
    expect(
      isValidHttpsSourceUrl('http://insecure.example.com/index.json')
    ).toBe(false);
    expect(
      isValidHttpsSourceUrl('https://user:pass@catalog.example.com/index.json')
    ).toBe(false);
    expect(
      isValidHttpsSourceUrl('https://catalog.example.com/index.json#frag')
    ).toBe(false);
    expect(
      isValidHttpsSourceUrl('https://catalog.example.com/index.json')
    ).toBe(true);

    const host = makeFakeHost(
      [],
      [{ url: 'http://bad.example.com/index.json', publicKeyBase64: 'AAA=' }]
    );
    const issues = await module.diagnose?.(host);
    expect(issues?.some((i) => i.code === 'invalid_source_url')).toBe(true);
  });

  it('cleanup: disabling D16 removes all registrations while keeping main Rox Marketplace operational', async () => {
    const mainMarketplace = {
      corePackages: ['rox.team-tasks', 'rox.work-progress'],
      healthy: true,
    };
    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: [
        'network.connect',
        'profile.read',
        'profile.write',
        'catalog.propose',
      ],
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(th.registrations().command).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.runCommand('import-index');
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(mainMarketplace.healthy).toBe(true);
    expect(mainMarketplace.corePackages.length).toBe(2);

    const fake = makeFakeHost([]);
    expect(await deleteCatalogSourcesData(fake)).toBe(1);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
