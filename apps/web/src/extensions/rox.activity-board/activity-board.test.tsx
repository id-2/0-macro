// Web tests for `rox.activity-board`: grouping, stale indicator on drop,
// duplicate-free reconnect, persistent prefs, PR/CI/task badges, permission
// denial handling, cleanup on disable, delete-data, rollback 0.1.2.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { render, waitFor } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import moduleCurrent from './index';
import {
  type ActivityCard,
  BOARD_PREFS_KEY,
  deleteAllActivityBoardData,
  loadBoardPrefs,
  saveBoardPrefs,
} from './model';
import modulePrev from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import {
  ActivityBoardPanel,
  boardListenerCount,
  getBoardState,
  resetBoardState,
} from './views';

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

function makeRenderHost(overrides: Partial<Host> = {}): Host {
  const store = new Map<string, unknown>();
  const base: Host = {
    context: {
      packageId: 'rox.activity-board',
      version: '0.1.3',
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
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: <T,>(k: string) =>
        (k === 'stale-after-seconds' ? 60 : 'project') as T,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { ...base, ...overrides };
}

afterEach(() => {
  vi.useRealTimers();
});

describe('rox.activity-board web (B14)', () => {
  it('success: groups sessions across projects and renders executor, PR, CI and task badges', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(2000);
    resetBoardState();
    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    const s1: ActivityCard = {
      sessionId: 'S1',
      projectId: 'P1',
      projectName: 'Alpha',
      title: 'Build',
      executorId: 'M1',
      executorHealth: 'connected',
      column: 'working',
      taskId: 'TASK-7',
      prNumber: 42,
      ciStatus: 'passing',
      sequence: 1,
    };
    const s3: ActivityCard = {
      sessionId: 'S3',
      projectId: 'P2',
      projectName: 'Beta',
      title: 'Release',
      executorId: 'M1',
      executorHealth: 'connected',
      column: 'completed',
      completedAtMs: 500,
      sequence: 1,
    };
    await testHost.emit({
      eventId: 'e1',
      name: 'session.updated',
      payload: { card: s1, nowMs: 1000 },
    });
    await testHost.emit({
      eventId: 'e2',
      name: 'session.updated',
      payload: { card: s3, nowMs: 1000 },
    });

    const ui = render(() => ActivityBoardPanel({ host: makeRenderHost() }));
    expect(ui.getByTestId('project-group-P1').textContent).toContain('Alpha');
    expect(ui.getByTestId('project-group-P1').textContent).toContain('TASK-7');
    expect(ui.getByTestId('project-group-P1').textContent).toContain('42');
    expect(ui.getByTestId('project-group-P1').textContent).toContain(
      'ci_passing'
    );
    expect(ui.getByTestId('project-group-P2').textContent).toContain('Beta');
    expect(ui.getByTestId('activity-board-freshness').textContent).toContain(
      'freshness_live'
    );
    expect(
      ui.container.querySelectorAll('button, input, select, textarea').length
    ).toBe(0);
    ui.unmount();
    await testHost.deactivate();
  });

  it('negative: source drop visibly shows stale and reconnect replay produces zero duplicates', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(2000);
    resetBoardState();
    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    const s1Working: ActivityCard = {
      sessionId: 'S1',
      projectId: 'P1',
      projectName: 'Alpha',
      title: 'Build',
      executorId: 'M1',
      executorHealth: 'connected',
      column: 'working',
      sequence: 1,
    };
    await testHost.emit({
      eventId: 'e1',
      name: 'session.updated',
      payload: { card: s1Working, nowMs: 1000 },
    });
    await testHost.emit({
      eventId: 'e-drop',
      name: 'session.updated',
      payload: { disconnected: true, nowMs: 1000 },
    });

    vi.setSystemTime(62_000);
    const staleUi = render(() =>
      ActivityBoardPanel({ host: makeRenderHost() })
    );
    expect(
      staleUi.getByTestId('activity-board-freshness').textContent
    ).toContain('freshness_stale');
    expect(staleUi.getByTestId('card-S1').textContent).not.toContain(
      'column_completed'
    );
    staleUi.unmount();

    // Reconnect replays S1 working twice, then S1 failed.
    await testHost.emit({
      eventId: 'e1',
      name: 'session.updated',
      payload: { card: s1Working, nowMs: 63_000 },
    });
    await testHost.emit({
      eventId: 'e1-dup',
      name: 'session.updated',
      payload: { card: s1Working, nowMs: 63_000 },
    });
    await testHost.emit({
      eventId: 'e-fail',
      name: 'session.updated',
      payload: {
        card: { ...s1Working, column: 'failed', sequence: 2 },
        nowMs: 64_000,
      },
    });

    expect(getBoardState().cardsBySession.size).toBe(1);
    expect(getBoardState().cardsBySession.get('S1')?.column).toBe('failed');
    await testHost.deactivate();
  });

  it('persists grouping, filter, and collapsed column preferences in host.storage', async () => {
    const host = makeRenderHost();
    await saveBoardPrefs(host, {
      groupBy: 'status',
      columnFilter: 'working',
      projectFilter: 'P1',
      searchQuery: 'build',
      collapsedColumns: ['completed'],
      showOfflineExecutors: false,
      columnOrder: ['attention', 'working', 'failed', 'completed'],
    });
    expect((await host.storage.list()).includes(BOARD_PREFS_KEY)).toBe(true);
    const loaded = await loadBoardPrefs(host);
    expect(loaded).toEqual({
      groupBy: 'status',
      columnFilter: 'working',
      projectFilter: 'P1',
      searchQuery: 'build',
      collapsedColumns: ['completed'],
      showOfflineExecutors: false,
      columnOrder: ['attention', 'working', 'failed', 'completed'],
    });
  });

  it('handles permission denial gracefully on sessions.list reload', async () => {
    resetBoardState();
    const baseHost = makeRenderHost();
    const deniedHost = makeRenderHost({
      context: { ...baseHost.context },
      data: {
        sessions: {
          list: async () => {
            throw { code: 'permission_denied', message: 'denied' };
          },
        },
      } as unknown as Host['data'],
    });
    const ui = render(() => ActivityBoardPanel({ host: deniedHost }));
    await waitFor(() => {
      expect(
        ui.getByTestId('activity-board-permission-denied').textContent
      ).toContain('error_permission_denied');
    });
    ui.unmount();
  });

  it('cleanup: disable unregisters handlers, clears listeners, delete-data wipes dismissals', async () => {
    resetBoardState();
    const host = makeRenderHost();
    await host.storage.set('dismissals/S2', { dismissedAt: 1 });
    expect(await deleteAllActivityBoardData(host)).toBe(1);

    const testHost = createTestHost({
      manifest: toWebManifest(manifest),
      module: moduleCurrent,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 2,
      objectAction: 1,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(boardListenerCount()).toBe(0);
    expect(await testHost.emit({ name: 'session.updated', payload: {} })).toBe(
      0
    );

    const prevHost = createTestHost({
      manifest: toWebManifest(prevManifest),
      module: modulePrev,
    });
    await prevHost.activate();
    expect(prevManifest.version).toBe('0.1.2');
    await prevHost.deactivate();
  });

  it('hydrates board cards from host.data.sessions.list on mount', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(5000);
    resetBoardState();
    const baseHost = makeRenderHost();
    const liveHost: Host = {
      ...baseHost,
      context: { ...baseHost.context, locale: 'ru' },
      data: {
        sessions: {
          list: async () => [
            {
              ref: {
                type: 'agent-session',
                id: 'S-live',
                title: 'Agent Session',
              },
              status: 'running',
            },
          ],
        },
      } as unknown as Host['data'],
    };

    const ui = render(() => ActivityBoardPanel({ host: liveHost }));
    await waitFor(() => {
      expect(getBoardState().cardsBySession.get('S-live')?.title).toBe(
        'Сессия агента'
      );
      expect(ui.getByTestId('card-S-live').textContent).toContain(
        'Сессия агента'
      );
    });
    ui.unmount();
  });
});
