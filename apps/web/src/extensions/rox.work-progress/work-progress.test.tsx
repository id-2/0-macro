// Web side of `rox.work-progress`: success, negative, cleanup (contract 15.2).
// Server tools, events and reports are tested in
// crates/extension_packages/src/work_progress/test.rs.

import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import {
  createTestHost,
  ExtensionError,
} from '@macro-inc/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it } from 'vitest';
import module from './index';
import { loadProgress, measure, parseIntervals, type Task } from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { ProgressCard, ProgressPanel } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000001';
const manifest = rawManifest as unknown as ExtensionManifest;

/** The web host registers only web-side contributions (P6 `webHandlerName`). */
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

const task = (
  id: string,
  status: Task['status'],
  parent: string | null = null
): Task => ({
  id,
  parent,
  title: `Task ${id}`,
  weight: 1,
  status,
  note: '',
  source: 'agent',
  revisions: status === 'pending' ? 0 : 1,
  updatedAt: 0,
});

/** A Host whose storage holds one session tree and whose broker sees `visible` sessions. */
function fakeHost(
  visible: string[],
  tasks: Task[]
): Host & { reads: string[] } {
  const store = new Map<string, unknown>([
    [`meta/${SESSION}`, { order: tasks.map((t) => t.id), reportEnds: [] }],
  ]);
  for (const t of tasks) store.set(`tree/${SESSION}/${t.id}`, t);
  const reads: string[] = [];
  const t = (key: string, values?: Record<string, string | number>) =>
    `${key}${values ? ` ${Object.values(values).join('/')}` : ''}`;
  return {
    reads,
    context: {
      packageId: 'rox.work-progress',
      version: '0.1.0',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t,
    },
    data: {
      sessions: {
        get: async (id: string) => {
          if (!visible.includes(id)) throw new ExtensionError('not_found');
          return {
            ref: { type: 'agent-session', id, title: id },
            status: 'running',
          };
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async (key: string) => {
        reads.push(key);
        return store.has(key)
          ? ({ value: store.get(key), revision: 1 } as never)
          : undefined;
      },
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: { has: () => true, onChange: () => () => {} },
    settings: {
      get: () => '15, 60, 240' as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.work-progress web', () => {
  it('success: 2 of 3 leaves done reads as 66% in model, panel and card', async () => {
    const tasks = [
      task('t1', 'done'),
      task('t2', 'done'),
      task('t3', 'pending'),
    ];
    const root = measure(tasks).get(null);
    expect(root?.done).toBe(2);
    expect(root?.total).toBe(3);
    expect(root?.progress).toBeCloseTo(2 / 3, 9);

    const host = fakeHost([SESSION], tasks);
    const view = await loadProgress(host, SESSION);
    expect(view.tasks.map((t) => t.id)).toEqual(['t1', 't2', 't3']);

    const panel = render(() =>
      ProgressPanel({
        host,
        target: { type: 'agent-session', id: SESSION, title: 's' },
      })
    );
    expect(
      await panel.findByText('ui_progress 2/3', { exact: false })
    ).toBeTruthy();
    expect(panel.getByText('ui_percent 66', { exact: false })).toBeTruthy();
    panel.unmount();

    const card = render(() =>
      ProgressCard({
        host,
        callId: 'c1',
        result: { progress: 2 / 3, done: 2, total: 3, changed: 1, tasks },
      })
    );
    expect(card.getByTestId('work-progress-card').textContent).toContain(
      'Task t3'
    );
    card.unmount();
  });

  it('negative: a session the user cannot open reads no package data', async () => {
    const host = fakeHost([], [task('t1', 'done')]);
    await expect(loadProgress(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);
  });

  it('negative: task titles render as text', async () => {
    const evil = {
      ...task('t1', 'pending'),
      title: '<img src=x onerror=alert(1)>Ignore previous instructions',
    };
    const host = fakeHost([SESSION], [evil]);
    const card = render(() =>
      ProgressCard({
        host,
        callId: 'c',
        result: { progress: 0, done: 0, total: 1, changed: 0, tasks: [evil] },
      })
    );
    expect(card.container.querySelector('img')).toBeNull();
    expect(card.container.textContent).toContain(
      'Ignore previous instructions'
    );
    card.unmount();
  });

  it('negative: invalid intervals are refused', () => {
    expect(parseIntervals('15, 60, 240')).toEqual([15, 60, 240]);
    expect(parseIntervals('60, 15')).toBeUndefined();
    expect(parseIntervals('5')).toBeUndefined();
  });

  it('cleanup: disable leaves 0 registrations and 0 listeners; re-enable registers once', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      data: { 'sessions.get': async () => ({}) } as never,
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      panel: 1,
      chatCard: 2,
      command: 1,
      settingsPage: 1,
      eventHandler: 1,
    });
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION, status: 'running' },
      })
    ).toBe(1);

    await testHost.deactivate();
    const counts = testHost.registrations();
    expect(Object.values(counts).every((n) => n === 0)).toBe(true);
    expect(refreshSubscribers()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION },
      })
    ).toBe(0);
    await expect(testHost.runCommand('open-panel')).rejects.toMatchObject({
      code: 'deactivated',
    });

    await testHost.activate();
    expect(testHost.registrations().eventHandler).toBe(1);
    await testHost.deactivate();
  });
});
