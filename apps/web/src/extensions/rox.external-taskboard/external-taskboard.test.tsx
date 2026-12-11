// Web tests for `rox.external-taskboard` (B19): list & kanban rendering, account switch
// cache purge, diagnose on missing auth/permissions, disable cleanup, and rollback 0.1.0.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { fireEvent, render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import moduleCurrent from './index';
import {
  deleteAllTaskboardData,
  type ExternalWorkItem,
  loadCachedBoard,
  type SyncStateView,
  switchAccountPurge,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { ExternalBoardPanel, taskboardListenerCount } from './views';

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;
const toWebManifest = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter'
  ),
});

function makeHost(
  items: ExternalWorkItem[],
  syncState?: SyncStateView,
  perms = ['tasks.read', 'sessions.read', 'connections.use', 'network.connect']
): Host {
  const store = new Map<string, unknown>([['items/proj-X', items]]);
  if (syncState) store.set('sync/proj-X', syncState);
  return {
    context: {
      packageId: 'rox.external-taskboard',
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
      get: <T,>(k: string) =>
        (k === 'default-layout' ? 'board' : 'github') as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.external-taskboard web (B19)', () => {
  const sampleItems: ExternalWorkItem[] = [
    {
      projectId: 'proj-X',
      source: 'linear',
      externalId: 'ENG-1',
      title: 'Backlog item',
      statusId: 'Backlog',
      statusCategory: 'backlog',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    },
    {
      projectId: 'proj-X',
      source: 'linear',
      externalId: 'ENG-2',
      title: 'Todo item',
      statusId: 'Todo',
      statusCategory: 'todo',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    },
    {
      projectId: 'proj-X',
      source: 'linear',
      externalId: 'ENG-3',
      title: 'Active item',
      statusId: 'In Progress',
      statusCategory: 'in_progress',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    },
    {
      projectId: 'proj-X',
      source: 'linear',
      externalId: 'ENG-4',
      title: 'Review item',
      statusId: 'In Review',
      statusCategory: 'in_review',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    },
    {
      projectId: 'proj-X',
      source: 'linear',
      externalId: 'ENG-5',
      title: 'Done item',
      statusId: 'Done',
      statusCategory: 'done',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    },
  ];

  it('success: renders kanban 5 columns, toggles to list view, and shows sync state', async () => {
    const host = makeHost(sampleItems, {
      projectId: 'proj-X',
      source: 'linear',
      status: 'ok',
      pagesDone: 3,
      itemsLoaded: 5,
      accountFingerprint: 'acct-A',
    });
    const ui = render(() =>
      ExternalBoardPanel({
        host,
        target: { type: 'project', id: 'proj-X', title: 'X' },
      })
    );
    expect(await ui.findByTestId('taskboard-kanban-view')).toBeTruthy();
    expect(ui.getByTestId('kanban-col-backlog').textContent).toContain('ENG-1');
    expect(ui.getByTestId('kanban-col-in_review').textContent).toContain(
      'ENG-4'
    );
    expect(ui.getByTestId('kanban-col-done').textContent).toContain('ENG-5');
    expect(ui.getByTestId('taskboard-sync-status').textContent).toContain(
      'status_ok'
    );

    fireEvent.click(ui.getByTestId('layout-list-btn'));
    expect(ui.getByTestId('taskboard-list-view').textContent).toContain(
      'ENG-3'
    );
    ui.unmount();
  });

  it('negative: diagnose reports missing tasks.read and missing connection/network auth', async () => {
    const diags = await moduleCurrent.diagnose!(makeHost([], undefined, []));
    expect(diags.map((d) => d.code)).toContain('permission_revoked');
    expect(diags.map((d) => d.code)).toContain('AUTH_REQUIRED');
  });

  it('cleanup: account switch purges all old-account rows, disable leaves 0 registrations, delete-data empties store', async () => {
    const rowsA: ExternalWorkItem[] = Array.from({ length: 120 }, (_, idx) => ({
      projectId: 'proj-X',
      source: 'github',
      externalId: `GH-${idx + 1}`,
      title: `Issue ${idx + 1}`,
      statusId: 'open',
      statusCategory: 'todo',
      labels: [],
      url: '',
      accountFingerprint: 'acct-A',
    }));
    const host = makeHost(rowsA);
    expect(await switchAccountPurge(host, 'proj-X', 'acct-B')).toBe(120);
    expect((await loadCachedBoard(host, 'proj-X')).items).toHaveLength(0);
    expect(await deleteAllTaskboardData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      settingsPage: 1,
      objectAction: 1,
      command: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(taskboardListenerCount()).toBe(0);

    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.0');
    await prevHost.deactivate();
  });
});
