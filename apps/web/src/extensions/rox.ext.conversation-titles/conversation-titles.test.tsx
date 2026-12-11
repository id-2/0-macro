// Tests for `rox.ext.conversation-titles` (D20):
// - Acceptance (§9): topic change triggers model.call + sessions.rename and updates title
// - Negative: manually edited title is preserved (0 model calls, 0 renames), manual refresh returns title_pinned
// - Cleanup: disable leaves 0 registrations, delete-data wipes storage while keeping existing titles

import type {
  ExtensionManifest,
  Handler,
  Host,
} from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it } from 'vitest';
import extensionModule, { deleteExtensionData, diagnose } from './index';
import {
  pinTitle,
  refreshConversationTitle,
  seedGeneratedTitle,
  TitleRefusalError,
  titleFromOutput,
} from './model';
import { activeListenerCount, openRefresh, subscribeRefresh } from './refresh';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

function makeHostStub(modelReply = '**Rust Lifetime Errors**') {
  const storage = new Map<string, unknown>();
  const modelCalls: { sessionId: string; prompt: string }[] = [];
  const renames: { sessionId: string; title: string }[] = [];

  const host: Host = {
    context: {
      packageId: 'rox.ext.conversation-titles',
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
    data: {
      model: {
        complete: async (req: { sessionId: string; prompt: string }) => {
          modelCalls.push(req);
          return { text: modelReply };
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
      get: ((k: string) => {
        const defaults: Record<string, unknown> = {
          'target-words': 5,
          'target-cjk-characters': 10,
          'max-input-bytes': 4096,
          'max-output-tokens': 64,
          'timeout-ms': 60000,
          scope: 'classic-chats',
          'min-prompts-before-retitle': 2,
        };
        return defaults[k];
      }) as Host['settings']['get'],
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, storage, modelCalls, renames };
}

function makeTestModule() {
  return {
    ...extensionModule,
    handlers: {
      ...extensionModule.handlers,
      onTurnFinished: (async () => {}) as Handler,
      runRetitleSweep: (async () => {}) as Handler,
    },
  };
}

let disposeRender: (() => void) | undefined;
afterEach(() => {
  disposeRender?.();
  disposeRender = undefined;
  document.body.innerHTML = '';
});

describe('rox.ext.conversation-titles (D20)', () => {
  it('acceptance: updates title on topic change via model.call + sessions.rename', async () => {
    openRefresh();
    const { host, modelCalls, renames } = makeHostStub(
      '**Rust Lifetime Errors**\nDetails'
    );
    await seedGeneratedTitle(host, 'C', 'Trip Plan');

    const outcome = await refreshConversationTitle(host, {
      sessionId: 'C',
      currentTitle: 'Trip Plan',
      titleIsGenerated: true,
      prompts: [
        { seq: 1, text: 'plan a trip to Rome' },
        { seq: 2, text: 'explain this Rust lifetime error' },
      ],
      rename: async (sessionId, title) => {
        renames.push({ sessionId, title });
      },
    });

    expect(outcome).toEqual({
      status: 'renamed',
      previous: 'Trip Plan',
      title: 'Rust Lifetime Errors',
    });
    expect(modelCalls).toHaveLength(1);
    expect(modelCalls[0]?.prompt).toContain('"currentTitle":"Trip Plan"');
    expect(renames).toEqual([
      { sessionId: 'C', title: 'Rust Lifetime Errors' },
    ]);
  });

  it('negative: manually edited title is preserved with 0 model calls and explicit refresh fails title_pinned', async () => {
    openRefresh();
    const { host, modelCalls, renames } = makeHostStub('Postgres MVCC');

    // 1. Core-flagged manual title "My notes".
    const outcome = await refreshConversationTitle(host, {
      sessionId: 'D',
      currentTitle: 'My notes',
      titleIsGenerated: false,
      prompts: [
        { seq: 1, text: 'draft notes' },
        { seq: 2, text: 'explain PostgreSQL MVCC' },
      ],
      rename: async (sessionId, title) => {
        renames.push({ sessionId, title });
      },
    });

    expect(outcome).toEqual({ status: 'skipped-manual', title: 'My notes' });
    expect(modelCalls).toHaveLength(0);
    expect(renames).toHaveLength(0);

    // 2. Explicit refresh on manual title refuses with title_pinned.
    await expect(
      refreshConversationTitle(host, {
        sessionId: 'D',
        currentTitle: 'My notes',
        titleIsGenerated: false,
        prompts: [{ seq: 1, text: 'new topic' }],
        explicitRefresh: true,
        rename: async () => {},
      })
    ).rejects.toBeInstanceOf(TitleRefusalError);

    // 3. Out-of-band manual rename detected via lastGeneratedTitle mismatch -> 0 model calls.
    await seedGeneratedTitle(host, 'E', 'Auto Title');
    const outOfBand = await refreshConversationTitle(host, {
      sessionId: 'E',
      currentTitle: 'Edited By User',
      titleIsGenerated: true,
      prompts: [{ seq: 1, text: 'completely new topic' }],
      rename: async () => {
        throw new Error('must not rename');
      },
    });
    expect(outOfBand).toEqual({
      status: 'skipped-manual',
      title: 'Edited By User',
    });
    expect(modelCalls).toHaveLength(0);
    expect(titleFromOutput('*Keep* and *Compare*')).toBe(
      '*Keep* and *Compare*'
    );
  });

  it('cleanup: disable leaves 0 registrations, settings view renders, delete-data wipes storage', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
    });
    await testHost.activate();
    subscribeRefresh(() => {});
    expect(activeListenerCount()).toBe(1);
    expect(testHost.registrations().command).toBe(1);
    expect(testHost.registrations().objectAction).toBe(1);
    expect(testHost.registrations().backgroundTask).toBe(1);

    const { host, storage } = makeHostStub();
    expect(await diagnose(host)).toEqual([]);
    await pinTitle(host, 'C');
    expect(storage.size).toBe(1);

    const root = document.createElement('div');
    document.body.appendChild(root);
    disposeRender = render(() => SettingsPage({ host }), root);
    expect(
      root.querySelector('[data-testid="conversation-titles-settings"]')
        ?.textContent
    ).toContain('ui_diag_ok');

    const removed = await deleteExtensionData(host);
    expect(removed).toBe(1);
    expect(storage.size).toBe(0);

    await testHost.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
