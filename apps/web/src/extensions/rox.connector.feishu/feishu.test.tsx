// Web tests for `rox.connector.feishu` (D26).

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module, { feishuListenerCount } from './index';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { ACCOUNT_KEY, clearFeishuData, ResultCard } from './views';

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

describe('rox.connector.feishu web', () => {
  it('success: result card renders permitted test document title and text', () => {
    const card = render(() =>
      ResultCard({
        host: { ui: { t: (k: string) => k } } as never,
        callId: 'c1',
        result: {
          title: 'Q4 Roadmap',
          content: 'Milestone 1: Extensions',
          mode: 'simulated',
        },
      })
    );
    expect(card.getByTestId('feishu-result-card').textContent).toContain(
      'Q4 Roadmap'
    );
    expect(card.getByTestId('feishu-result-card').textContent).toContain(
      'Milestone 1'
    );
    card.unmount();
  });

  it('negative: diagnose reports missing lark-cli without auto-install', async () => {
    const problems = await module.diagnose?.({
      permissions: { has: () => true },
      storage: {
        get: async () => ({ value: { state: 'not-installed' }, revision: 1 }),
      },
    } as never);
    expect(problems).toEqual([
      { code: 'cli_missing', messageKey: 'error_cli_missing' },
    ]);
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners, delete-data clears cache, 0.1.0 rollback ok', async () => {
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
    expect(feishuListenerCount()).toBe(1);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(feishuListenerCount()).toBe(0);

    const store = new Map<string, unknown>([
      [ACCOUNT_KEY, { state: 'connected' }],
    ]);
    await clearFeishuData({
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
