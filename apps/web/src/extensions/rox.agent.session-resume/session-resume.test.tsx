// Web unit tests for `rox.agent.session-resume`: success, negative (awaiting-decision manual confirm), diagnose, cleanup.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { fireEvent, render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module from './index';
import { isValidConcurrency, type ResumeMarkerView } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { RecoveryCard } from './views';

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
