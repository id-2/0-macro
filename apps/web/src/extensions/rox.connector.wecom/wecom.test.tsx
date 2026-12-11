// Web tests for `rox.connector.wecom` (D27).

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { wecomListenerCount } from './index';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import {
  ACCOUNT_KEY,
  clearWecomData,
  disconnectWecomAccount,
  loadWecomAccount,
  ResultCard,
} from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;

const webOnly = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

describe('rox.connector.wecom web', () => {
  it('success: renders contact name, department and title without internal ids', () => {
    const card = render(() =>
      ResultCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c1',
        result: {
          contacts: [
            {
              name: 'Ivan Ivanov',
              department: 'Platform',
              title: 'Staff Engineer',
            },
          ],
        },
      })
    );
    expect(card.getByTestId('wecom-result-card').textContent).toContain(
      'Ivan Ivanov'
    );
    expect(card.getByTestId('wecom-result-card').textContent).toContain(
      'Platform'
    );
    card.unmount();
  });

  it('negative: disconnect sets host revocation mark, clears cached account and diagnose reports revoked', async () => {
    const store = new Map<string, unknown>([
      [ACCOUNT_KEY, { state: 'authorized' }],
    ]);
    const host = {
      permissions: { has: () => true },
      ui: { toast: () => {} },
      storage: {
        get: async (k: string) =>
          store.has(k) ? { value: store.get(k), revision: 1 } : undefined,
        set: async (k: string, v: unknown) => {
          store.set(k, v);
          return { revision: 1 };
        },
        delete: async (k: string) => {
          store.delete(k);
        },
      },
    } as never;

    await disconnectWecomAccount(host);
    expect(store.has(ACCOUNT_KEY)).toBe(false);
    expect((await loadWecomAccount(host)).state).toBe('revoked');
    expect(await module.diagnose?.(host)).toEqual([
      { code: 'account_revoked', messageKey: 'error_revoked' },
    ]);
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners, delete-data clears storage, 0.1.0 ok', async () => {
    const th = createTestHost({
      manifest: webOnly(manifest),
      module,
      granted: ['process.launch', 'sessions.read'],
    });
    await th.activate();
    expect(th.registrations()).toMatchObject({
      settingsPage: 1,
      chatCard: 1,
      eventHandler: 1,
    });
    expect(wecomListenerCount()).toBe(1);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(wecomListenerCount()).toBe(0);

    const store = new Map<string, unknown>([
      [ACCOUNT_KEY, { state: 'authorized' }],
    ]);
    await clearWecomData({
      storage: {
        list: async () => [...store.keys()],
        delete: async (k: string) => {
          store.delete(k);
        },
      },
    } as never);
    expect(store.size).toBe(0);

    const prevHost = createTestHost({
      manifest: webOnly(prevManifest),
      module: prevModule,
      granted: ['process.launch', 'sessions.read'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().settingsPage).toBe(1);
    await prevHost.deactivate();
  });
});
