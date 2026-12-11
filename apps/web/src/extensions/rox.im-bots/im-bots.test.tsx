// Web tests for `rox.im-bots` (D25): acceptance, negative, cleanup, previous release.

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { imBotListenerCount } from './index';
import {
  clearImBotsData,
  imChatKey,
  imMessageKey,
  makeSecretRef,
  saveBot,
} from './model';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { ReplyCard } from './views';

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

describe('rox.im-bots web', () => {
  it('success: composite keys isolate 2 bots with same event/chat and card renders simulator badge', () => {
    expect(imChatKey('A', 'c-1')).not.toBe(imChatKey('B', 'c-1'));
    expect(imMessageKey('A', 'evt-1')).not.toBe(imMessageKey('B', 'evt-1'));
    expect(makeSecretRef('A')).toBe('im-bots/A');

    const card = render(() =>
      ReplyCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c-1',
        result: {
          botId: 'A',
          chatId: 'c-1',
          operationId: 'reply:A|evt-1',
          status: 'confirmed',
          mode: 'simulated',
        },
      })
    );
    expect(card.getByTestId('reply-mode').textContent).toBe('state_simulator');
    card.unmount();
  });

  it('negative: live channel rejected when live-channels=false and duplicate appId rejected', async () => {
    const store = new Map<string, unknown>();
    const fakeHost = {
      settings: { get: () => false },
      storage: {
        get: async (k: string) =>
          store.has(k) ? { value: store.get(k), revision: 1 } : undefined,
        set: async (k: string, v: unknown) => {
          store.set(k, v);
          return { revision: 1 };
        },
      },
    } as never;

    await expect(
      saveBot(fakeHost, {
        botId: 'live-1',
        label: 'Live Feishu',
        platform: 'feishu',
        appId: 'app-1',
        secretRef: makeSecretRef('live-1'),
        state: 'stopped',
        accessMode: 'owner',
      })
    ).rejects.toThrow('error_live_disabled');

    await saveBot(fakeHost, {
      botId: 'A',
      label: 'Sim A',
      platform: 'simulator-feishu',
      appId: 'app-same',
      secretRef: makeSecretRef('A'),
      state: 'running',
      accessMode: 'owner',
    });
    await expect(
      saveBot(fakeHost, {
        botId: 'B',
        label: 'Sim B',
        platform: 'simulator-feishu',
        appId: 'app-same',
        secretRef: makeSecretRef('B'),
        state: 'running',
        accessMode: 'owner',
      })
    ).rejects.toThrow('error_conflict');
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners, diagnose works, delete-data clears storage', async () => {
    const th = createTestHost({
      manifest: webOnly(manifest),
      module,
      granted: ['secrets.use', 'sessions.read', 'sessions.start'],
    });
    await th.activate();
    expect(th.registrations()).toMatchObject({
      settingsPage: 1,
      chatCard: 1,
      command: 1,
      eventHandler: 1,
    });
    expect(imBotListenerCount()).toBe(1);

    await th.runCommand('check-setup');
    expect(
      await module.diagnose?.({ permissions: { has: () => true } } as never)
    ).toEqual([]);
    expect(
      await module.diagnose?.({
        permissions: { has: (c: string) => c !== 'secrets.use' },
      } as never)
    ).toEqual([
      { code: 'permission_revoked', messageKey: 'error_configuration' },
    ]);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(imBotListenerCount()).toBe(0);

    const store = new Map<string, unknown>([['im-bots/list', []]]);
    await clearImBotsData({
      storage: {
        list: async () => [...store.keys()],
        delete: async (k: string) => {
          store.delete(k);
        },
      },
    } as never);
    expect(store.size).toBe(0);

    // Previous version 0.1.0 smoke check for rollback.
    const prevHost = createTestHost({
      manifest: webOnly(prevManifest),
      module: prevModule,
      granted: ['secrets.use', 'sessions.read', 'sessions.start'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().command).toBe(1);
    await prevHost.deactivate();
    expect(Object.values(prevHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
