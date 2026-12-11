// Web tests for `rox.connector.dingtalk` (D28).

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { dingtalkListenerCount } from './index';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { ACCOUNT_KEY, clearDingtalkData, ResultCard } from './views';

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

describe('rox.connector.dingtalk web', () => {
  it('success: renders test schedule events for the requested date', () => {
    const card = render(() =>
      ResultCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c1',
        result: {
          date: '2027-01-15',
          events: [
            { id: 'e1', summary: 'Standup', start: '09:00', end: '09:30' },
            {
              id: 'e2',
              summary: 'Design Review',
              start: '14:00',
              end: '15:00',
            },
          ],
        },
      })
    );
    expect(card.getByTestId('dingtalk-result-card').textContent).toContain(
      'Standup'
    );
    expect(card.getByTestId('dingtalk-result-card').textContent).toContain(
      'Design Review'
    );
    card.unmount();
  });

  it('negative: diagnose reports auth_denied on signed-out state without triggering login', async () => {
    const problems = await module.diagnose?.({
      permissions: { has: () => true },
      storage: {
        get: async () => ({ value: { state: 'signed-out' }, revision: 1 }),
      },
    } as never);
    expect(problems).toEqual([
      { code: 'auth_denied', messageKey: 'error_auth_denied' },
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
    expect(dingtalkListenerCount()).toBe(1);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(dingtalkListenerCount()).toBe(0);

    const store = new Map<string, unknown>([
      [ACCOUNT_KEY, { state: 'connected' }],
    ]);
    await clearDingtalkData({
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
