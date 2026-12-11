// Web tests for `rox.provider-limits` (B10): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import { deleteProviderLimitsData, type ProviderReading } from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { LimitsPanel } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) => c.kind !== 'backgroundTask'
  ),
};

function makeFakeHost(
  readings: ProviderReading[],
  secretRef = 'secret_ref:ds-1'
): Host & { store: Map<string, unknown> } {
  const store = new Map<string, unknown>();
  for (const r of readings) store.set(`readings/${r.provider}`, r);
  return {
    store,
    context: {
      packageId: 'rox.provider-limits',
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
      t: (k, vals) => (vals ? `${k}:${Object.values(vals).join(',')}` : k),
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
      get: <T,>(key: string) =>
        (key === 'deepseek-secret-ref' ? secretRef : 'weekly') as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.provider-limits web', () => {
  it('success: compares two distinct provider quotas side by side with source and reset time', async () => {
    const readings: ProviderReading[] = [
      {
        provider: 'p1-runtime',
        status: 'ok',
        level: 'normal',
        source: 'runtime',
        windows: [
          {
            kind: 'weekly',
            remainingPercent: 60,
            usedPercent: 40,
            resetsAt: '2027-01-04T00:00:00Z',
          },
        ],
        lastUpdatedAt: '2027-01-01T10:00:00Z',
        errorCode: null,
      },
      {
        provider: 'p2-api',
        status: 'ok',
        level: 'critical',
        source: 'api',
        windows: [
          {
            kind: 'weekly',
            remainingPercent: 5,
            usedPercent: 95,
            resetsAt: '2027-01-02T00:00:00Z',
          },
        ],
        lastUpdatedAt: '2027-01-01T10:00:00Z',
        errorCode: null,
      },
    ];
    const host = makeFakeHost(readings);
    const view = render(() => LimitsPanel({ host }));
    expect(
      await view.findByTestId('provider-remaining-p1-runtime')
    ).toBeTruthy();
    expect(view.getByTestId('provider-remaining-p1-runtime').textContent).toBe(
      'value_left:60'
    );
    expect(view.getByTestId('provider-remaining-p2-api').textContent).toBe(
      'value_left:5'
    );
    expect(
      view.getByTestId('provider-row-p2-api').getAttribute('data-level')
    ).toBe('critical');
    expect(view.getByTestId('provider-source-p1-runtime').textContent).toBe(
      'value_source:runtime'
    );
    expect(view.getByTestId('provider-source-p2-api').textContent).toBe(
      'value_source:api'
    );
    expect(view.getByTestId('provider-reset-p2-api').textContent).toContain(
      '2027-01-02T00:00:00Z'
    );
    view.unmount();
  });

  it('negative: missing readings show Unknown + last update time and diagnose flags raw API key', async () => {
    const readings: ProviderReading[] = [
      {
        provider: 'p3-empty',
        status: 'unknown',
        level: 'unknown',
        source: 'runtime',
        windows: [
          {
            kind: 'weekly',
            remainingPercent: null,
            usedPercent: null,
            resetsAt: null,
          },
        ],
        lastUpdatedAt: null,
        errorCode: null,
      },
      {
        provider: 'deepseek',
        status: 'key-rejected',
        level: 'unknown',
        source: 'api',
        windows: [],
        lastUpdatedAt: '2027-01-01T09:00:00Z',
        errorCode: 'error_key_rejected',
      },
    ];
    const host = makeFakeHost(readings, 'sk-raw-leaked-key');
    const view = render(() => LimitsPanel({ host }));
    expect(await view.findByTestId('provider-remaining-p3-empty')).toBeTruthy();
    expect(view.getByTestId('provider-remaining-p3-empty').textContent).toBe(
      'value_unknown'
    );
    expect(view.getByTestId('provider-updated-p3-empty').textContent).toContain(
      'value_never'
    );
    expect(view.getByTestId('provider-error-deepseek').textContent).toBe(
      'error_key_rejected'
    );
    expect(view.container.textContent).not.toContain('sk-raw-leaked-key');
    view.unmount();

    const issues = await module.diagnose?.(host);
    expect(issues?.some((i) => i.code === 'invalid_secret_ref')).toBe(true);
  });

  it('cleanup: disable clears registrations and listeners; delete-data clears readings; 0.1.0 rollback loads', async () => {
    const th = createTestHost({
      manifest: webManifest,
      module,
      granted: ['connections.use', 'network.connect', 'secrets.use'],
    });
    await th.activate();
    expect(th.registrations().panel).toBe(1);
    expect(th.registrations().command).toBe(1);
    expect(activeListenerCount()).toBe(1);

    await th.runCommand('refresh-limits');
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const fake = makeFakeHost([
      {
        provider: 'p1',
        status: 'ok',
        level: 'normal',
        source: 'runtime',
        windows: [],
        lastUpdatedAt: '2027-01-01T10:00:00Z',
        errorCode: null,
      },
    ]);
    expect(await deleteProviderLimitsData(fake)).toBe(1);
    expect(fake.store.size).toBe(0);
    expect((previousRawManifest as { version: string }).version).toBe('0.1.0');
    expect(previousModule.handlers).toBeDefined();
  });
});
