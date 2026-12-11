// Web unit tests for `rox.subagent-claude-code`: success, negative, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import {
  createTestHost,
  ExtensionError,
} from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module from './index';
import { isValidClaudeExecutable, loadDelegations } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { DelegationCard } from './views';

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

function fakeHost(
  visible: string[],
  granted: Set<string>,
  exe = 'claude'
): Host & { reads: string[] } {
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
    context: {
      packageId: 'rox.subagent-claude-code',
      version: '0.1.1',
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
