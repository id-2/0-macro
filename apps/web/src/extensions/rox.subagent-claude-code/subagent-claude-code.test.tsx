// Web unit tests for `rox.subagent-claude-code`: success, stream/approval/slot, negative, diagnose, cleanup.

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
import { isValidClaudeExecutable, loadDelegations } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { DelegationCard, ProviderIconSlot } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000109';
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
  exe = 'claude'
): Host & { reads: string[]; store: Map<string, unknown> } {
  const reads: string[] = [];
  const store = new Map<string, unknown>([
    [`session/${SESSION}/delegations`, ['claude-a', 'claude-b']],
    [
      'delegation/claude-a',
      {
        delegationId: 'claude-a',
        actingSessionId: SESSION,
        product: 'Claude Code',
        pid: 5001,
        stopReason: 'completed',
        answer: 'A-1',
        diagnostic: null,
      },
    ],
    [
      'delegation/claude-b',
      {
        delegationId: 'claude-b',
        actingSessionId: SESSION,
        product: 'Claude Code',
        pid: 5002,
        stopReason: 'completed',
        answer: 'B-2',
        diagnostic: null,
      },
    ],
  ]);
  return {
    reads,
    store,
    context: {
      packageId: 'rox.subagent-claude-code',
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
            : 'dont-ask') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.subagent-claude-code web', () => {
  beforeEach(() => installMockUiKit());
  afterEach(() => resetExtensionUiKit());

  it('success: loads two isolated delegations with distinct answers and renders safely', async () => {
    const host = fakeHost(
      [SESSION],
      new Set(['sessions.read', 'process.launch'])
    );
    const items = await loadDelegations(host, SESSION);
    expect(items.map((x) => x.answer)).toEqual(['A-1', 'B-2']);
    expect(items[0]?.pid).not.toBe(items[1]?.pid);

    const card = render(() =>
      DelegationCard({
        host,
        callId: 'c1',
        result: {
          delegationId: 'claude-a',
          product: 'Claude Code',
          stopReason: 'completed',
          answer: 'A-1',
          diagnostic: null,
        },
      })
    );
    expect(card.getByTestId('claude-answer').textContent).toBe('A-1');
    expect(card.container.textContent).not.toContain('STDERR-MARKER');
    card.unmount();
  });

  it('success: renders stream log, approval card, pause/cancel controls, and provider-icon slot', async () => {
    const host = fakeHost(
      [SESSION],
      new Set(['sessions.read', 'process.launch'])
    );
    const icon = render(() =>
      ProviderIconSlot({
        host,
        slot: 'provider-icon',
        props: { provider: 'claude-code' },
      })
    );
    expect(icon.getByTestId('claude-provider-icon').textContent).toContain(
      'CC'
    );
    icon.unmount();

    const card = render(() =>
      DelegationCard({
        host,
        callId: 'c-live',
        result: {
          delegationId: 'claude-live',
          actingSessionId: SESSION,
          product: 'Claude Code',
          stopReason: 'running',
          streamEvents: [
            { seq: 1, kind: 'init', text: 'Session initialized.' },
          ],
          pendingApproval: {
            requestId: 'req-1',
            toolName: 'write_file',
            summary: 'Update config.json',
            risk: 'medium',
            status: 'pending',
          },
        },
      })
    );
    fireEvent.click(card.getByTestId('claude-approve-btn'));
    await Promise.resolve();
    expect(host.store.get('approval/claude-live/req-1')).toMatchObject({
      status: 'approved',
    });
    fireEvent.click(card.getByTestId('claude-pause-btn'));
    await Promise.resolve();
    expect(host.store.get('control/claude-live')).toMatchObject({
      paused: true,
    });
    fireEvent.click(card.getByRole('tab', { name: 'ui_tab_stream' }));
    expect(card.getByTestId('claude-stream-log').textContent).toContain(
      'Session initialized.'
    );
    card.unmount();
  });

  it('negative: refuses inaccessible session before storage read and flags invalid CLI in diagnose', async () => {
    const host = fakeHost([], new Set(['sessions.read']), '/usr/bin/env');
    await expect(loadDelegations(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);
    expect(isValidClaudeExecutable('/usr/bin/env')).toBe(false);

    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_process_launch_missing'
    );
    expect(issues?.map((i) => i.messageKey)).toContain(
      'diag_executable_invalid'
    );
  });

  it('cleanup: disable clears all registrations and listeners', async () => {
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
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    await expect(
      testHost.runCommand('cancel-delegation')
    ).rejects.toMatchObject({ code: 'deactivated' });
  });
});
