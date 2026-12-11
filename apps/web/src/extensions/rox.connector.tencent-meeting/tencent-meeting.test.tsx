// Web tests for `rox.connector.tencent-meeting` (D30).

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { tmeetListenerCount } from './index';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { ACCOUNT_KEY, clearTmeetData, ResultCard } from './views';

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

describe('rox.connector.tencent-meeting web', () => {
  it('success: renders localized day meetings in user time zone Europe/Moscow', () => {
    const card = render(() =>
      ResultCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c1',
        result: {
          date: '2027-01-15',
          timeZone: 'Europe/Moscow',
          meetings: [
            {
              id: 'M1',
              subject: 'Midnight Sync',
              localDate: '2027-01-15',
              localTime: '00:30',
              timeZone: 'Europe/Moscow',
            },
          ],
        },
      })
    );
    const text = card.getByTestId('tmeet-result-card').textContent ?? '';
    expect(text).toContain('Europe/Moscow');
    expect(text).toContain('00:30');
    expect(text).toContain('Midnight Sync');
    card.unmount();
  });

  it('negative: renders policy refusal alert when meeting change is not allowed', () => {
    const card = render(() =>
      ResultCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c2',
        result: { errorKey: 'error_change_not_allowed' },
      })
    );
    expect(card.getByRole('alert').textContent).toBe(
      'error_change_not_allowed'
    );
    card.unmount();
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
    expect(tmeetListenerCount()).toBe(1);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(tmeetListenerCount()).toBe(0);

    const store = new Map<string, unknown>([
      [ACCOUNT_KEY, { state: 'connected' }],
    ]);
    await clearTmeetData({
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
