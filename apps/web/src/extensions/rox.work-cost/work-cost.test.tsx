// Web tests for `rox.work-cost` (B18): tariff/totals/cache split, unpriced flag,
// permission revoke, cleanup on disable, delete-data, and rollback 0.1.0.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  deleteAllWorkCostData,
  loadWorkCostReport,
  type WorkCostReportView,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { WorkCostCard, WorkCostPanel, workCostListenerCount } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;
const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

function makeHost(
  report?: WorkCostReportView,
  perms = ['sessions.read']
): Host {
  const store = new Map<string, unknown>();
  if (report) store.set(`report/${report.sessionId}`, report);
  return {
    context: {
      packageId: 'rox.work-cost',
      version: '0.1.1',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, v) => `${k}${v ? ` ${Object.values(v).join('/')}` : ''}`,
    },
    data: {} as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 1 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async (opts) =>
        [...store.keys()].filter((k) => k.startsWith(opts?.prefix ?? '')),
    },
    permissions: { has: (c) => perms.includes(c), onChange: () => () => {} },
    settings: {
      get: <T,>() => true as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.work-cost web (B18)', () => {
  const fullReport: WorkCostReportView = {
    sessionId: 'S',
    pricingVersion: 7,
    currency: 'USD',
    displayCurrency: 'USD',
    sessionTotalUsd: 3.1,
    familyTotalUsd: 5.1,
    familyTotalDisplay: 5.1,
    cacheSplit: { readUsd: 0.1, writeUsd: 0.0 },
    partial: false,
    steps: [
      { stepIndex: 1, costUsd: 3.0, unpricedCalls: 0 },
      { stepIndex: 2, costUsd: 0.1, unpricedCalls: 0 },
    ],
    children: [{ sessionId: 'C', costUsd: 2.0, unpricedCalls: 0 }],
  };

  it('success: renders tariff version 7, 3.10 session total, 5.10 family total and cache split', async () => {
    const host = makeHost(fullReport);
    const panel = render(() =>
      WorkCostPanel({
        host,
        target: { type: 'agent-session', id: 'S', title: 'S' },
      })
    );
    expect(
      await panel.findByText('label_tariff_version 7', { exact: false })
    ).toBeTruthy();
    expect(panel.container.textContent).toContain('3.10');
    expect(panel.container.textContent).toContain('5.10');
    expect(panel.container.textContent).toContain('0.10');
    panel.unmount();
  });

  it('negative: marks unknown price explicitly and blocks reads when permission is revoked', async () => {
    const partialReport: WorkCostReportView = {
      ...fullReport,
      sessionTotalUsd: 0,
      familyTotalUsd: 0,
      partial: true,
    };
    const card = render(() =>
      WorkCostCard({
        host: makeHost(partialReport),
        callId: 'c1',
        result: partialReport,
      })
    );
    expect(card.getByTestId('work-cost-card').textContent).toContain(
      'label_unpriced'
    );
    card.unmount();

    const deniedHost = makeHost(fullReport, []);
    await expect(loadWorkCostReport(deniedHost, 'S')).rejects.toMatchObject({
      code: 'permission_denied',
    });
    const diags = await moduleCurrent.diagnose!(deniedHost);
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
  });

  it('cleanup: disable clears registrations and listeners, delete-data empties cache', async () => {
    const host = makeHost(fullReport);
    expect(await deleteAllWorkCostData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      chatCard: 1,
      objectAction: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(workCostListenerCount()).toBe(0);

    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.2');
    await prevHost.deactivate();
  });

  it('formats sub-cent USD amounts with 4 decimals while keeping >= 0.01 and 0 at 2 decimals', async () => {
    const subCentReport: WorkCostReportView = {
      ...fullReport,
      sessionId: 'S-sub',
      sessionTotalUsd: 0.001319,
      familyTotalUsd: 0.001319,
      familyTotalDisplay: 0.001319,
      cacheSplit: { readUsd: 0, writeUsd: 0.00042 },
    };
    const panel = render(() =>
      WorkCostPanel({
        host: makeHost(subCentReport),
        target: { type: 'agent-session', id: 'S-sub', title: 'S-sub' },
      })
    );
    expect(
      await panel.findByText('label_session_total 0.0013/USD', { exact: false })
    ).toBeTruthy();
    expect(panel.container.textContent).toContain('0.0004');
    expect(panel.container.textContent).toContain('0.00');
    panel.unmount();
  });
});
