// Tests for `rox.agent.session-collab` (D14):
// - Acceptance (§9): view-only, limited write, and fork sharing
// - Negative: view-only refuses write & fork; revocation closes stream and blocks re-entry immediately
// - Cleanup: disable leaves 0 registrations, clears streams & listeners, delete-data wipes storage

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
  CollabRefusalError,
  forkSharedSession,
  grantShare,
  listAudit,
  openShared,
  revokeShare,
  submitSharedPrompt,
} from './model';
import {
  activeListenerCount,
  hasActiveViewerStream,
  openRefresh,
  subscribeRefresh,
} from './refresh';
import manifest from './rox-extension.json';
import { CollabPanel } from './views';

function makeHostStub() {
  const storage = new Map<string, unknown>();
  const prompts: string[] = [];
  let forkSeq = 0;

  const host: Host = {
    context: {
      packageId: 'rox.agent.session-collab',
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
      sessions: {
        get: async (id: string): Promise<SessionSnapshot> => ({
          ref: { type: 'agent-session', id, title: 'Shared Session' },
          status: 'idle',
        }),
        start: async (): Promise<SessionSnapshot> => {
          forkSeq += 1;
          return {
            ref: {
              type: 'agent-session',
              id: `F${forkSeq}`,
              title: 'Shared Session (Copy)',
            },
            status: 'idle',
          };
        },
        submit: async (req: { value: { prompt: string } }) => {
          prompts.push(req.value.prompt);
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
        k === 'default-tier'
          ? 'view'
          : k === 'allow-fork-by-default'
            ? false
            : k === 'share-ttl-hours'
              ? 0
              : 20) as Host['settings']['get'],
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, storage, prompts };
}

function makeTestModule() {
  return {
    ...extensionModule,
    handlers: {
      ...extensionModule.handlers,
      toolCollabStatus: (async () => ({ shares: [] })) as Handler,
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

describe('rox.agent.session-collab (D14)', () => {
  it('acceptance: view-only, limited write, and idempotent fork sharing work with UI panel', async () => {
    openRefresh();
    const { host, prompts } = makeHostStub();

    await grantShare(host, {
      sessionId: 'S',
      ownerUserId: 'owner-o',
      granteeUserId: 'viewer-v',
      tier: 'write',
      allowFork: true,
    });

    const opened = await openShared(host, 'S', 'viewer-v');
    expect(opened.tier).toBe('write');
    expect(hasActiveViewerStream('S', 'viewer-v')).toBe(true);

    await submitSharedPrompt(host, 'S', 'viewer-v', 'Add regression test');
    expect(prompts).toEqual(['Add regression test']);

    const fork1 = await forkSharedSession(host, 'S', 'viewer-v', 'op-1');
    const fork2 = await forkSharedSession(host, 'S', 'viewer-v', 'op-1');
    expect(fork1.childSessionId).toBe('F1');
    expect(fork1.replayed).toBe(false);
    expect(fork2.childSessionId).toBe('F1');
    expect(fork2.replayed).toBe(true);

    const root = document.createElement('div');
    document.body.appendChild(root);
    disposeRender = render(
      () =>
        CollabPanel({
          host,
          target: { type: 'agent-session', id: 'S', title: 'Shared Session' },
          currentUserId: 'owner-o',
        }),
      root
    );
    await new Promise((r) => setTimeout(r, 0));
    expect(
      root.querySelector('[data-testid="session-collab-shares"]')?.textContent
    ).toContain('viewer-v');
  });

  it('negative: view-only refuses write & fork; revocation closes stream and blocks re-entry immediately', async () => {
    openRefresh();
    const { host, prompts } = makeHostStub();

    await grantShare(host, {
      sessionId: 'S',
      ownerUserId: 'owner-o',
      granteeUserId: 'viewer-v',
      tier: 'view',
      allowFork: false,
    });
    await openShared(host, 'S', 'viewer-v');
    expect(hasActiveViewerStream('S', 'viewer-v')).toBe(true);

    await expect(
      submitSharedPrompt(host, 'S', 'viewer-v', 'mutate')
    ).rejects.toMatchObject({
      reason: 'write_refused',
    });
    expect(prompts).toHaveLength(0);

    await expect(
      forkSharedSession(host, 'S', 'viewer-v', 'op-deny')
    ).rejects.toMatchObject({
      reason: 'fork_refused',
    });

    const closed = await revokeShare(host, 'S', 'owner-o', 'viewer-v');
    expect(closed).toBe(true);
    expect(hasActiveViewerStream('S', 'viewer-v')).toBe(false);

    await expect(openShared(host, 'S', 'viewer-v')).rejects.toBeInstanceOf(
      CollabRefusalError
    );
    await expect(openShared(host, 'S', 'viewer-v')).rejects.toMatchObject({
      reason: 'revoked',
    });

    const audit = await listAudit(host, 'S');
    expect(audit.map((r) => r.action)).toContain('prompt-refused');
    expect(audit.map((r) => r.action)).toContain('fork-refused');
    expect(audit.map((r) => r.action)).toContain('revoke');
    expect(audit.map((r) => r.action)).toContain('reentry-refused');
  });

  it('cleanup: disable leaves 0 registrations, clears streams, and delete-data wipes storage', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: makeTestModule(),
    });
    await testHost.activate();
    subscribeRefresh(() => {});
    expect(activeListenerCount()).toBe(1);
    expect(testHost.registrations().objectAction).toBe(1);
    expect(testHost.registrations().command).toBe(1);

    const { host, storage } = makeHostStub();
    expect(await diagnose(host)).toEqual([]);
    await grantShare(host, {
      sessionId: 'S',
      ownerUserId: 'owner-o',
      granteeUserId: 'viewer-v',
      tier: 'view',
      allowFork: false,
    });
    expect(storage.size).toBeGreaterThanOrEqual(2);
    const removed = await deleteExtensionData(host);
    expect(removed).toBeGreaterThanOrEqual(2);
    expect(storage.size).toBe(0);

    await testHost.deactivate();
    expect(activeListenerCount()).toBe(0);
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
