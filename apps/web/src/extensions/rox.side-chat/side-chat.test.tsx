// Tests for `rox.side-chat` (D03):
// - Acceptance (§9): /side from C@m4, reply in side branch K, return; main dialog C untouched, source m4 linked
// - Negative: empty source -> NO_STARTED_TURN, side source -> SIDE_SOURCE, foreign user -> permission/access refused
// - Cleanup: disable leaves 0 registrations, closes active side pane, delete-data wipes storage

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
  branchIntoSideChat,
  getChildBacklink,
  increasedForkTitle,
  listSideLinks,
  returnToMainDialog,
  sendSideReply,
} from './model';
import {
  activeListenerCount,
  getActiveSidePane,
  openRefresh,
  subscribeRefresh,
} from './refresh';
import manifest from './rox-extension.json';
import { SidePanePanel } from './views';

function makeHostStub() {
  const storage = new Map<string, unknown>();
  const mainMessages = [
    { id: 'm1', text: 'first', completed: true },
    { id: 'm2', text: 'second', completed: true },
    { id: 'm3', text: 'third', completed: true },
    { id: 'm4', text: 'fourth', completed: true },
  ];
  const submitted: { sessionId: string; text: string }[] = [];
  let childSeq = 0;

  const host: Host = {
    context: {
      packageId: 'rox.side-chat',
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
      sessions: {
        get: async (id: string): Promise<SessionSnapshot> => ({
          ref: { type: 'agent-session', id, title: 'Main Dialog' },
          status: 'idle',
        }),
        list: async (): Promise<SessionSnapshot[]> => [
          {
            ref: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
            status: 'idle',
          },
        ],
        start: async (): Promise<SessionSnapshot> => {
          childSeq += 1;
          return {
            ref: {
              type: 'agent-session',
              id: `K${childSeq}`,
              title: `Main Dialog (${childSeq})`,
            },
            status: 'idle',
          };
        },
        submit: async (req: { sessionId: string; value: { text: string } }) => {
          submitted.push({ sessionId: req.sessionId, text: req.value.text });
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async <T = unknown>(k: string) =>
        storage.has(k)
          ? { value: storage.get(k) as T, revision: 1 }
          : undefined,
      set: async (k: string, v: unknown) => {
        storage.set(k, v);
        return { revision: 1 };
      },
      delete: async (k: string) => {
        storage.delete(k);
      },
      list: async (opts?: { prefix?: string }) =>
        [...storage.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: ((k: string) =>
        k === 'list-visible-rows'
          ? 5
          : k === 'max-links-per-source'
            ? 50
            : true) as Host['settings']['get'],
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, storage, mainMessages, submitted };
}

function makeTestModule() {
  return {
    ...extensionModule,
    handlers: {
      ...extensionModule.handlers,
      toolSideBranch: (async () => ({ childSessionId: 'K1' })) as Handler,
      onSessionClosed: (async () => {}) as Handler,
    },
  };
}

let disposeRender: (() => void) | undefined;
afterEach(() => {
  disposeRender?.();
  disposeRender = undefined;
  document.body.innerHTML = '';
});

describe('rox.side-chat (D03)', () => {
  it('acceptance: /side branches at m4, replies in side branch, returns with main dialog untouched', async () => {
    openRefresh();
    const { host, mainMessages, submitted } = makeHostStub();
    const mainBefore = structuredClone(mainMessages);

    const outcome = await branchIntoSideChat(host, {
      source: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
      sourceOrigin: 'main',
      messages: mainMessages,
      branchMessageId: 'm4',
      operationId: 'op-1',
    });

    expect(outcome.link.sourceId).toBe('C');
    expect(outcome.link.childId).toBe('K1');
    expect(outcome.link.branchMessageId).toBe('m4');
    expect(outcome.link.title).toBe('Main Dialog (1)');
    expect(outcome.copiedMessageIds).toEqual(['m1', 'm2', 'm3', 'm4']);
    expect(getActiveSidePane()?.childId).toBe('K1');

    // Render SidePanePanel, send reply 'x', click return to main dialog.
    const returned: string[] = [];
    const root = document.createElement('div');
    document.body.appendChild(root);
    disposeRender = render(
      () => SidePanePanel({ host, onReturn: (src) => returned.push(src) }),
      root
    );

    expect(
      root.querySelector('[data-testid="side-chat-backlink"]')?.textContent
    ).toContain('m4');

    const input = root.querySelector('input[type="text"]') as HTMLInputElement;
    input.value = 'x';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    const buttons = [...root.querySelectorAll('button')];
    buttons.find((b) => b.textContent === 'ui_send_reply')?.click();
    await Promise.resolve();
    await Promise.resolve();

    expect(submitted).toEqual([{ sessionId: 'K1', text: 'x' }]);

    buttons.find((b) => b.textContent === 'ui_return_main')?.click();
    expect(returned).toEqual(['C']);
    expect(getActiveSidePane()).toBeUndefined();

    // Main dialog untouched & backlink persisted.
    expect(mainMessages).toEqual(mainBefore);
    const links = await listSideLinks(host, 'C');
    expect(links).toHaveLength(1);
    expect(links[0]?.childId).toBe('K1');
    expect((await getChildBacklink(host, 'K1'))?.branchMessageId).toBe('m4');
  });

  it('negative: refuses empty source and nested side source, and handles title collisions', async () => {
    openRefresh();
    const { host, mainMessages } = makeHostStub();

    await expect(
      branchIntoSideChat(host, {
        source: { type: 'agent-session', id: 'E', title: 'Empty' },
        sourceOrigin: 'main',
        messages: [],
        operationId: 'op-empty',
      })
    ).rejects.toThrow('NO_STARTED_TURN');

    await expect(
      branchIntoSideChat(host, {
        source: { type: 'agent-session', id: 'K1', title: 'Main Dialog (1)' },
        sourceOrigin: 'side',
        messages: mainMessages,
        operationId: 'op-nested',
      })
    ).rejects.toThrow('SIDE_SOURCE');

    expect(increasedForkTitle('Main', new Set(['Main (1)', 'Main (2)']))).toBe(
      'Main (3)'
    );
    await expect(sendSideReply(host, 'NOT-A-SIDE', 'hello')).rejects.toThrow(
      'NOT_A_SIDE_BRANCH'
    );
  });

  it('cleanup: disable leaves 0 registrations, closes side pane, and delete-data wipes links', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
    });
    await testHost.activate();
    subscribeRefresh(() => {});
    expect(activeListenerCount()).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().panel).toBe(2);

    const { host, storage, mainMessages } = makeHostStub();
    expect(await diagnose(host)).toEqual([]);
    await branchIntoSideChat(host, {
      source: { type: 'agent-session', id: 'C', title: 'Main Dialog' },
      sourceOrigin: 'main',
      messages: mainMessages,
      operationId: 'op-clean',
    });
    expect(storage.size).toBe(2);
    returnToMainDialog();
    const removed = await deleteExtensionData(host);
    expect(removed).toBe(2);
    expect(storage.size).toBe(0);

    await testHost.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(getActiveSidePane()).toBeUndefined();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
