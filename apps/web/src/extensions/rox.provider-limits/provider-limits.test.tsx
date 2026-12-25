// Web tests for `rox.provider-limits` (B10): acceptance success, negative, cleanup.
import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { render } from '@solidjs/testing-library';
import { For } from 'solid-js';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import module, { activeListenerCount } from './index';
import {
  deleteProviderLimitsData,
  type ProviderReading,
  parseRateLimitHeaders,
  summarizeReadings,
} from './model';
import previousModule from './previous/index';
import previousRawManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { LimitsFooterDisclosure, LimitsHeaderPill, LimitsPanel } from './views';

function installTestUiKit() {
  const pass = (p: { children?: unknown; [k: string]: unknown }) => (
    <div data-testid={p['data-testid'] as string | undefined}>
      {p.children as never}
    </div>
  );
  const CardStub = Object.assign(pass, {
    Header: pass,
    Body: pass,
    Footer: pass,
    Title: pass,
    Description: pass,
  });
  const PanelStub = Object.assign(pass, {
    Header: pass,
    Toolbar: pass,
    Body: pass,
    Footer: pass,
  });
  const kit: Partial<ExtensionUiKit> = {
    Card: CardStub,
    Panel: PanelStub,
    Badge: (p: { children?: unknown; 'data-testid'?: string }) => (
      <span data-testid={p['data-testid']}>{p.children as never}</span>
    ),
    CountBadge: (p: { count: number }) => <span>{p.count}</span>,
    ProgressRing: (p: { fraction: number | null }) => (
      <svg
        data-stub="progress-ring"
        data-fraction={p.fraction === null ? 'null' : String(p.fraction)}
        aria-hidden="true"
      />
    ),
    ProgressPill: (p: { label: string; 'data-testid'?: string }) => (
      <span data-testid={p['data-testid']}>{p.label}</span>
    ),
    EmptyStatePanel: (p: { title?: string; description?: string }) => (
      <div>
        <span>{p.title}</span>
        <span>{p.description}</span>
      </div>
    ),
    Button: (p: {
      children?: unknown;
      onClick?: () => void;
      'data-testid'?: string;
    }) => (
      <button type="button" data-testid={p['data-testid']} onClick={p.onClick}>
        {p.children as never}
      </button>
    ),
    Tabs: (p: {
      options: readonly { value: string; label: string }[];
      onChange: (v: string) => void;
      'aria-label'?: string;
    }) => (
      <div role="tablist" aria-label={p['aria-label']}>
        <For each={p.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              onClick={() => p.onChange(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
  };
  registerExtensionUiKit(kit as ExtensionUiKit);
}

beforeAll(installTestUiKit);
afterAll(() => resetExtensionUiKit());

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
    expect((previousRawManifest as { version: string }).version).toBe('0.1.2');
    expect(previousModule.handlers).toBeDefined();
  });

  it('parses rate-limit headers, summarizes without averaging, and renders footer/header quota slots', async () => {
    const openai = parseRateLimitHeaders({
      provider: 'openai',
      headers: {
        'x-ratelimit-limit-requests': '100',
        'x-ratelimit-remaining-requests': '15',
        'x-ratelimit-reset-requests': '2027-01-01T12:00:00Z',
      },
      observedAt: '2027-01-01T10:00:00Z',
      warnAtPercent: 80,
    });
    expect(openai.status).toBe('ok');
    expect(openai.level).toBe('warn');
    expect(openai.windows[0]?.remainingPercent).toBe(15);

    const anthropicMissing = parseRateLimitHeaders({
      provider: 'anthropic',
      headers: { 'anthropic-ratelimit-requests-limit': '0' },
      observedAt: '2027-01-01T10:00:00Z',
    });
    expect(anthropicMissing.status).toBe('unknown');
    expect(anthropicMissing.windows[0]?.remainingPercent).toBeNull();

    const summary = summarizeReadings([openai, anthropicMissing]);
    expect(summary).toMatchObject({ total: 2, warn: 1, unknown: 1, normal: 0 });

    const host = makeFakeHost([openai, anthropicMissing]);
    const footer = render(() =>
      LimitsFooterDisclosure({
        host,
        slot: 'sidebar-footer-disclosure',
        props: {},
      })
    );
    expect(
      await footer.findByText('label_summary_warn:1', { exact: false })
    ).toBeTruthy();
    footer.unmount();

    const header = render(() =>
      LimitsHeaderPill({
        host,
        slot: 'thread-header-row',
        props: { conversation: 'agent', conversationId: 's-1' },
      })
    );
    expect(
      await header.findByTestId('provider-limits-header-pill')
    ).toBeTruthy();
    header.unmount();
  });
});
