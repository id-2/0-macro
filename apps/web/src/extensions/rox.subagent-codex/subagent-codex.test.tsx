// Web unit tests for `rox.subagent-codex`: success, stream/approval/slot, negative, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost, ExtensionError } from '@rox-one/extension-sdk/testing';
import {
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import module from './index';
import { isValidCodexExecutable, loadDelegations } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { DelegationCard, ProviderIconSlot } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000108';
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
        data-provider={p['data-provider']}
        aria-label={p['aria-label']}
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
    Spinner: () => <span data-sdk="spinner" />,
    EmptyStatePanel: (p: any) => (
      <div role="status" data-sdk="empty-state">
        {p.description}
      </div>
    ),
  });
}

function fakeHost(
  visible: string[],
  granted: Set<string>,
  exe = 'codex'
): Host & { reads: string[]; store: Map<string, unknown> } {
  const reads: string[] = [];
  const store = new Map<string, unknown>([
    [`session/${SESSION}/delegations`, ['codex-c1']],
    [
      'delegation/codex-c1',
      {
        delegationId: 'codex-c1',
        actingSessionId: SESSION,
        product: 'Codex',
        stopReason: 'completed',
        answer: 'DONE-42',
        diagnostic: null,
      },
    ],
  ]);
  return {
    reads,
    store,
    context: {
      packageId: 'rox.subagent-codex',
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
    data: {
      sessions: {
        get: async (id: string) => {
          if (!visible.includes(id)) throw new ExtensionError('not_found');
          return {
            ref: { type: 'agent-session', id, title: id },
            status: 'running',
          };
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async (k: string) => {
        reads.push(k);
        return store.has(k)
          ? ({ value: store.get(k), revision: 1 } as never)
          : undefined;
      },
      set: async (k: string, v: unknown) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k: string) => {
        store.delete(k);
      },
      list: async () => [...store.keys()],
    },
    permissions: { has: (c) => granted.has(c), onChange: () => () => {} },
    settings: {
      get: (k: string) =>
        (k === 'executable-path'
          ? exe
          : k === 'dispose-grace-ms'
            ? 3000
            : 'never') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.subagent-codex web', () => {
  beforeEach(() => installMockUiKit());
  afterEach(() => resetExtensionUiKit());

  it('success: renders completed delegation answer safely and loads session records', async () => {
    const host = fakeHost(
      [SESSION],
      new Set(['sessions.read', 'process.launch'])
    );
    const items = await loadDelegations(host, SESSION);
    expect(items).toHaveLength(1);
    expect(items[0]?.answer).toBe('DONE-42');

    const card = render(() =>
      DelegationCard({
        host,
        callId: 'c1',
        result: {
          delegationId: 'codex-c1',
          product: 'Codex',
          stopReason: 'completed',
          answer: '<img src=x onerror=alert(1)>DONE-42',
          diagnostic: null,
        },
      })
    );
    expect(card.container.querySelector('img')).toBeNull();
    expect(card.getByTestId('codex-answer').textContent).toContain('DONE-42');
    card.unmount();
  });

  it('success: renders stream log, approval action card, session controls, and provider-icon slot', async () => {
    const host = fakeHost(
      [SESSION],
      new Set(['sessions.read', 'process.launch'])
    );
    const icon = render(() =>
      ProviderIconSlot({
        host,
        slot: 'provider-icon',
        props: { provider: 'codex' },
      })
    );
    expect(icon.getByTestId('codex-provider-icon').textContent).toContain('CX');
    icon.unmount();

    const card = render(() =>
      DelegationCard({
        host,
        callId: 'c-live',
        result: {
          delegationId: 'codex-live',
          actingSessionId: SESSION,
          product: 'Codex',
          stopReason: 'running',
          streamEvents: [
            { seq: 1, kind: 'init', text: 'Codex app-server initialized.' },
          ],
          pendingApproval: {
            requestId: 'req-2',
            toolName: 'exec_shell',
            summary: 'Run unit tests',
            risk: 'low',
            status: 'pending',
          },
        },
      })
    );
    fireEvent.click(card.getByTestId('codex-deny-btn'));
    await Promise.resolve();
    expect(host.store.get('approval/codex-live/req-2')).toMatchObject({
      status: 'denied',
    });
    fireEvent.click(card.getByTestId('codex-pause-btn'));
    await Promise.resolve();
    expect(host.store.get('control/codex-live')).toMatchObject({
      paused: true,
    });
    fireEvent.click(card.getByRole('tab', { name: 'ui_tab_stream' }));
    expect(card.getByTestId('codex-stream-log').textContent).toContain(
      'Codex app-server initialized.'
    );
    card.unmount();
  });

  it('negative: refuses inaccessible session before storage read and flags bad executable in diagnose', async () => {
    const host = fakeHost([], new Set(['sessions.read']), '/bin/sh');
    await expect(loadDelegations(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);
    expect(isValidCodexExecutable('/bin/sh')).toBe(false);

    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_process_launch_missing'
    );
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_executable_invalid'
    );
  });

  it('cleanup: disable removes all registrations and listeners cleanly', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'process.launch'],
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      chatCard: 1,
      command: 1,
      settingsPage: 1,
      slot: 1,
      eventHandler: 1,
    });
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION },
      })
    ).toBe(1);

    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION },
      })
    ).toBe(0);
    await expect(
      testHost.runCommand('cancel-delegation')
    ).rejects.toMatchObject({ code: 'deactivated' });
  });
});
