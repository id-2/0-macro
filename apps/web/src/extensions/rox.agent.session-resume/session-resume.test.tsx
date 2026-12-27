// Web unit tests for `rox.agent.session-resume`: success, backoff/quota controls, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import module from './index';
import {
  computeExponentialBackoffMs,
  isQuotaError,
  isValidConcurrency,
  QUEUE_CONTROL_KEY,
  type QueueControlState,
  type ResumeMarkerView,
} from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { RecoveryCard, RecoveryPanel } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000112';
const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
};

function installMockUiKit() {
  const base = getExtensionUiKit();
  const Card = Object.assign(
    (p: any) => (
      <div
        data-sdk="card"
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
      >
        {p.children}
      </div>
    ),
    {
      Header: (p: any) => <div>{p.children}</div>,
      Body: (p: any) => <div>{p.children}</div>,
      Footer: (p: any) => <div>{p.children}</div>,
      Title: (p: any) => <strong>{p.children}</strong>,
      Description: (p: any) => <p>{p.children}</p>,
      Metadata: (p: any) => <span>{p.children}</span>,
      Actions: (p: any) => <div>{p.children}</div>,
    }
  );
  registerExtensionUiKit({
    ...base,
    Card,
    Badge: (p: any) => (
      <span
        data-sdk="badge"
        data-variant={p.variant}
        data-testid={p['data-testid']}
      >
        {p.children}
      </span>
    ),
    Button: (p: any) => (
      <button
        type="button"
        data-sdk="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    Checkbox: Object.assign(
      (p: any) => (
        <input
          type="checkbox"
          data-sdk="checkbox"
          checked={Boolean(p.checked)}
          aria-label={p['aria-label']}
          onChange={(e) => p.onChange?.(e.currentTarget.checked)}
        />
      ),
      {
        Control: () => null,
        Indicator: () => null,
        Label: (p: any) => <span>{p.children}</span>,
      }
    ),
    ProgressPill: (p: any) => (
      <div role="progressbar" data-sdk="progress-pill" aria-label={p.label}>
        {p.label}
      </div>
    ),
    Tabs: (p: any) => (
      <div role="tablist" data-sdk="tabs" aria-label={p['aria-label']}>
        {(p.options ?? []).map((opt: any) => (
          <button
            type="button"
            role="tab"
            aria-selected={p.value === opt.value}
            onClick={() => p.onChange?.(opt.value)}
          >
            {opt.label}
          </button>
        ))}
      </div>
    ),
    Slider: Object.assign(
      (p: any) => <div data-sdk="slider">{p.children}</div>,
      {
        Label: (p: any) => <span>{p.children}</span>,
        ValueLabel: () => null,
        Track: (p: any) => <div>{p.children}</div>,
        Fill: () => null,
        Thumb: (p: any) => <div>{p.children}</div>,
        Input: () => null,
      }
    ),
    EmptyStatePanel: (p: any) => (
      <div role="status" data-sdk="empty-state">
        {p.description}
      </div>
    ),
  });
}

function fakeHost(
  granted: Set<string>,
  concurrency = 2
): { host: Host; store: Map<string, unknown> } {
  const store = new Map<string, unknown>([
    [
      `marker/${SESSION}`,
      {
        sessionId: SESSION,
        title: 'Refactor auth middleware',
        turnActionId: 'turn-T2',
        attempts: 1,
        status: 'awaiting-decision',
      } satisfies ResumeMarkerView,
    ],
  ]);
  const host: Host = {
    context: {
      packageId: 'rox.agent.session-resume',
      version: '0.1.3',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k) => k,
      openBeside: async () => {},
    },
    data: {} as unknown as Host['data'],
    storage: {
      get: async (k: string) =>
        store.has(k)
          ? ({ value: store.get(k), revision: 1 } as never)
          : undefined,
      set: async (k: string, v: unknown) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k: string) => {
        store.delete(k);
      },
      list: async (opts) =>
        [...store.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
    },
    permissions: { has: (c) => granted.has(c), onChange: () => () => {} },
    settings: {
      get: (k: string) =>
        (k === 'concurrency' ? concurrency : 'resume') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, store };
}

describe('rox.agent.session-resume web', () => {
  beforeEach(() => installMockUiKit());
  afterEach(() => resetExtensionUiKit());

  it('success & negative: recovery card offers manual Continue / Dismiss on second failure (awaiting-decision)', async () => {
    const { host, store } = fakeHost(
      new Set(['sessions.read', 'sessions.write'])
    );
    const item: ResumeMarkerView = {
      sessionId: SESSION,
      title: '<b>Refactor</b> auth middleware',
      turnActionId: 'turn-T2',
      attempts: 1,
      status: 'awaiting-decision',
    };
    const card = render(() =>
      RecoveryCard({ host, callId: 'c1', result: { items: [item] } })
    );
    expect(card.container.querySelector('b')).toBeNull();
    expect(card.getByTestId('resume-continue-btn')).toBeTruthy();
    expect(card.getByTestId('resume-dismiss-btn')).toBeTruthy();

    fireEvent.click(card.getByTestId('resume-continue-btn'));
    await Promise.resolve();
    await Promise.resolve();
    expect(store.has(`queue/${SESSION}`)).toBe(true);
    card.unmount();
  });

  it('success: exponential backoff, quota detection, and queue pause control', async () => {
    expect(computeExponentialBackoffMs(1, 5_000, 300_000)).toBe(5_000);
    expect(computeExponentialBackoffMs(3, 5_000, 300_000)).toBe(20_000);
    expect(computeExponentialBackoffMs(12, 5_000, 60_000)).toBe(60_000);
    expect(isQuotaError('rate_limit', 'HTTP 429 quota exceeded')).toBe(true);
    expect(isQuotaError('network', 'socket closed')).toBe(false);

    const { host, store } = fakeHost(
      new Set(['sessions.read', 'sessions.write'])
    );
    const panel = render(() => RecoveryPanel({ host }));
    const toggleBtn = await panel.findByTestId('resume-queue-toggle-btn');
    fireEvent.click(toggleBtn);
    await Promise.resolve();
    await Promise.resolve();
    const control = store.get(QUEUE_CONTROL_KEY) as QueueControlState;
    expect(control?.paused).toBe(true);
    panel.unmount();
  });

  it('negative: diagnose detects revoked sessions.write and out-of-range concurrency', async () => {
    const { host } = fakeHost(new Set(['sessions.read']), 9);
    expect(isValidConcurrency(9)).toBe(false);
    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_sessions_write_missing'
    );
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_concurrency_invalid'
    );
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'sessions.write'],
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      chatCard: 1,
      panel: 1,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    await expect(
      testHost.runCommand('continue-interrupted')
    ).rejects.toMatchObject({ code: 'deactivated' });
  });
});
