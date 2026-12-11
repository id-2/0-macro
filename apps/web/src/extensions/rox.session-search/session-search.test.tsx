// Tests for `rox.session-search` (D02):
// - Acceptance (§9): search in accessible scope & jump to matched message m7
// - Negative (ACL leak): foreign scope absent in search hits AND autocomplete suggestions
// - Cleanup: clean unregister on disable (0 registrations) + delete-data cleanup + diagnose

import type {
  ExtensionManifest,
  Handler,
  Host,
  SessionSnapshot,
} from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it } from 'vitest';
import extensionModule, { deleteExtensionData, diagnose } from './index';
import {
  buildSuggestions,
  type GotoTarget,
  recordRecentQuery,
  type SearchableMessage,
  searchAccessibleMessages,
} from './model';
import { activeListenerCount, subscribeRefresh } from './refresh';
import manifest from './rox-extension.json';
import { ResultsPanel } from './views';

const FIXTURE_MESSAGES: readonly SearchableMessage[] = [
  {
    sessionId: 'S1',
    sessionTitle: 'DB Pool Debugging',
    projectId: 'proj-a',
    messageId: 'm7',
    seq: 7,
    text: 'Applied pool leak fix in pooler.rs',
  },
  {
    sessionId: 'S2',
    sessionTitle: 'Current Session',
    projectId: 'proj-a',
    messageId: 'm1',
    seq: 1,
    text: 'Where did we fix the issue?',
  },
  {
    sessionId: 'S3',
    sessionTitle: 'Foreign User V Session',
    projectId: 'proj-a',
    messageId: 'm1',
    seq: 1,
    text: 'pool leak fix poolsecret-foreign-only',
  },
];

const USER_U_SESSIONS: readonly SessionSnapshot[] = [
  {
    ref: { type: 'agent-session', id: 'S1', title: 'DB Pool Debugging' },
    status: 'idle',
  },
  {
    ref: { type: 'agent-session', id: 'S2', title: 'Current Session' },
    status: 'running',
  },
];

function makeTestModule() {
  return {
    ...extensionModule,
    handlers: {
      ...extensionModule.handlers,
      toolSessionSearch: (async (
        _host: Host,
        call: { input: { query: string } }
      ) =>
        searchAccessibleMessages(
          new Set(['S1', 'S2']),
          FIXTURE_MESSAGES,
          call.input.query,
          {
            excludeSessionId: 'S2',
          }
        )) as Handler,
      toolSessionEventSearch: (async (
        _host: Host,
        call: { input: { query: string } }
      ) =>
        searchAccessibleMessages(
          new Set(['S1', 'S2']),
          FIXTURE_MESSAGES,
          call.input.query
        )) as Handler,
      toolSessionEventRead: (async () => ({ ok: true })) as Handler,
    },
  };
}

let disposeRender: (() => void) | undefined;
afterEach(() => {
  disposeRender?.();
  disposeRender = undefined;
  document.body.innerHTML = '';
});

describe('rox.session-search (D02)', () => {
  it('acceptance: finds phrase in accessible S1 and jumps to message m7', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
      data: {
        'sessions.list': () => [...USER_U_SESSIONS],
      },
    });
    await host.activate();

    const result = (await host.callAgentTool('session-search', {
      query: 'pool leak fix',
    })) as {
      hits: { sessionId: string; messageId: string; goto: GotoTarget }[];
    };
    expect(result.hits).toHaveLength(1);
    expect(result.hits[0]?.sessionId).toBe('S1');
    expect(result.hits[0]?.messageId).toBe('m7');
    expect(result.hits[0]?.goto).toEqual({
      sessionId: 'S1',
      messageId: 'm7',
      seq: 7,
    });

    // Render panel, verify jump button selects m7.
    const jumped: GotoTarget[] = [];
    const fakeHost: Host = {
      context: {
        packageId: 'rox.session-search',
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
        t: (k, vals) => (vals ? `${k}:${JSON.stringify(vals)}` : k),
      },
      data: {
        sessions: { list: async () => [...USER_U_SESSIONS] },
      } as unknown as Host['data'],
      storage: {
        get: async () => undefined,
        set: async () => ({ revision: 1 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: ((k: string) =>
          k === 'scope' ? 'all-accessible' : 50) as Host['settings']['get'],
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    };

    const root = document.createElement('div');
    document.body.appendChild(root);
    disposeRender = render(
      () =>
        ResultsPanel({
          host: fakeHost,
          messages: FIXTURE_MESSAGES,
          onJump: (t) => jumped.push(t),
        }),
      root
    );
    await new Promise((r) => setTimeout(r, 0));

    const input = root.querySelector(
      'input[type="search"]'
    ) as HTMLInputElement;
    input.value = 'pool leak fix';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    const searchBtn = root.querySelector('button') as HTMLButtonElement;
    searchBtn.click();
    await new Promise((r) => setTimeout(r, 0));

    const buttons = [...root.querySelectorAll('button')];
    const jumpBtn = buttons.find((b) => b.textContent === 'ui_jump_to_message');
    expect(jumpBtn).toBeDefined();
    jumpBtn?.click();
    expect(jumped).toEqual([{ sessionId: 'S1', messageId: 'm7', seq: 7 }]);

    await host.deactivate();
  });

  it('negative: foreign scope S3 is absent from both search hits and autocomplete suggestions', () => {
    const allowlistU = new Set(['S1', 'S2']);
    const search = searchAccessibleMessages(
      allowlistU,
      FIXTURE_MESSAGES,
      'pool leak fix',
      {
        scope: 'all-accessible',
      }
    );
    expect(search.hits.every((h) => h.sessionId !== 'S3')).toBe(true);
    expect(search.hits).toHaveLength(1);

    const suggestions = buildSuggestions(allowlistU, FIXTURE_MESSAGES, 'pool');
    expect(suggestions).toContain('pool');
    expect(suggestions).toContain('pooler');
    expect(suggestions.some((s) => s.includes('foreign'))).toBe(false);
  });

  it('cleanup: disable leaves zero registrations, drops listeners, and delete-data wipes storage', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
      data: { 'sessions.list': () => [...USER_U_SESSIONS] },
    });
    await host.activate();
    subscribeRefresh(() => {});
    expect(activeListenerCount()).toBe(1);
    expect(host.registrations().agentTool).toBe(3);
    expect(host.registrations().command).toBe(1);

    // Verify storage cleanup via deleteExtensionData.
    const backing = new Map<string, unknown>();
    const mockHost = {
      permissions: { has: (c: string) => c === 'sessions.read' },
      settings: {
        get: (k: string) =>
          k === 'max-search-results'
            ? 50
            : k === 'search-timeout-ms'
              ? 15000
              : 2,
      },
      storage: {
        get: async (k: string) =>
          backing.has(k) ? { value: backing.get(k), revision: 1 } : undefined,
        set: async (k: string, v: unknown) => {
          backing.set(k, v);
          return { revision: 1 };
        },
        delete: async (k: string) => {
          backing.delete(k);
        },
        list: async (opts?: { prefix?: string }) =>
          [...backing.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
      },
    } as unknown as Host;

    expect(await diagnose(mockHost)).toEqual([]);
    await recordRecentQuery(mockHost, 'pool leak fix', 1);
    expect(backing.size).toBe(1);
    const removed = await deleteExtensionData(mockHost);
    expect(removed).toBe(1);
    expect(backing.size).toBe(0);

    await host.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
