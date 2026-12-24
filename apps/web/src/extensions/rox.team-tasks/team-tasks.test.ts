import type {
  ExtensionManifest,
  Host,
  ObjectRef,
  SessionSnapshot,
  TaskSnapshot,
} from '@rox-one/extension-sdk';
import { createTestHost, fixtureRef } from '@rox-one/extension-sdk/testing';
import { render } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import {
  loadStoredPresets,
  PRESETS_STORAGE_KEY,
  resolvePresets,
  saveStoredPresets,
} from './core/delegate';
import { runStore } from './core/run-store';
import module from './index';
import manifestJson from './rox-extension.json';
import { PresetsPage } from './views/presets-page';
import { TaskRunsPanel } from './views/task-runs-panel';
import { TaskCardSlot, TaskRowBadgeSlot } from './views/task-slots';

const manifest = manifestJson as unknown as ExtensionManifest;
const PRESET = {
  name: 'Review',
  agentId: 'agent-a',
  instructions: 'Check the spec.',
};

function makeUiHost(
  overrides: {
    taskId?: string;
    sessions?: SessionSnapshot[];
    setTask?: ReturnType<typeof vi.fn>;
    start?: ReturnType<typeof vi.fn>;
    list?: ReturnType<typeof vi.fn>;
    open?: ReturnType<typeof vi.fn>;
    settings?: Record<string, unknown>;
  } = {}
): { host: Host; store: Map<string, unknown> } {
  const store = new Map<string, unknown>();
  const settingsMap = new Map<string, unknown>(
    Object.entries(overrides.settings ?? {})
  );
  const host: Host = {
    context: {
      packageId: 'rox.team-tasks',
      version: '0.1.3',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: (overrides.open ?? vi.fn(async () => {})) as Host['ui']['open'],
      openBeside: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (k, v) => `${k}${v ? ` ${Object.values(v).join('/')}` : ''}`,
    },
    data: {
      tasks: {
        get: async (id: string) => ({
          ref: { type: 'task', id, title: 'Demo task' },
          status: 'todo',
        }),
        list: async () => [],
        update: async (id: string, change: { status: string }) => ({
          ref: { type: 'task', id, title: 'Demo task' },
          status: change.status,
        }),
      },
      sessions: {
        list: (overrides.list ??
          vi.fn(async (filter?: { taskId?: string }) =>
            (overrides.sessions ?? []).filter(
              (s) => !filter?.taskId || s.taskId === filter.taskId
            )
          )) as Host['data']['sessions']['list'],
        start: (overrides.start ??
          vi.fn(async (req: { taskId?: string }) => ({
            ref: { type: 'agent-session', id: 's-new', title: 'New run' },
            status: 'no_messages',
            taskId: req.taskId,
          }))) as Host['data']['sessions']['start'],
        setTask: (overrides.setTask ??
          vi.fn(async () => {})) as Host['data']['sessions']['setTask'],
      },
    } as unknown as Host['data'],
    storage: {
      get: async <T>(k: string) =>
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
      get: <T>(k: string) => settingsMap.get(k) as T,
      set: async (k, v) => {
        settingsMap.set(k, v);
      },
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
  return { host, store };
}

function setup(options: { presets?: unknown[]; status?: string } = {}) {
  const task = fixtureRef('task', 'Write the spec') as ObjectRef<'task'>;
  const sessions = new Map<string, SessionSnapshot>();
  const start = vi.fn(
    async (req: {
      agentId: string;
      taskId?: string;
      idempotencyKey: string;
    }) => {
      const existing = sessions.get(req.idempotencyKey);
      if (existing) return existing;
      const snapshot: SessionSnapshot = {
        ref: {
          type: 'agent-session',
          id: `s-${sessions.size + 1}`,
          title: 'run',
        },
        status: 'no_messages',
        taskId: req.taskId,
      };
      sessions.set(req.idempotencyKey, snapshot);
      return snapshot;
    }
  );
  const update = vi.fn(
    async (
      _id: string,
      change: { status?: string }
    ): Promise<TaskSnapshot> => ({
      ref: task,
      status: change.status ?? 'todo',
    })
  );
  const setTask = vi.fn(
    async (req: { sessionId: string; taskId: string | null }) => {
      for (const [k, s] of sessions) {
        if (s.ref.id === req.sessionId) {
          sessions.set(k, {
            ...s,
            taskId: req.taskId ?? undefined,
          });
        }
      }
    }
  );
  const list = vi.fn(async (filter?: { taskId?: string }) =>
    [...sessions.values()].filter(
      (s) => !filter?.taskId || s.taskId === filter.taskId
    )
  );
  const testHost = createTestHost({
    manifest,
    module,
    settings: { 'delegation-presets': (options.presets ?? [PRESET]) as never },
    data: {
      'tasks.get': (async () => ({
        ref: task,
        status: options.status ?? 'todo',
      })) as never,
      'tasks.update': update as never,
      'sessions.start': start as never,
      'sessions.list': list as never,
      'sessions.setTask': setTask as never,
    },
  });
  return { testHost, task, start, update, setTask, list, sessions };
}

describe('rox.team-tasks', () => {
  it('delegates once per action, links the run and advances the status', async () => {
    const { testHost, task, start, update } = setup();
    await testHost.activate();
    await testHost.runObjectAction('delegate-task', [task]);
    await testHost.runObjectAction('delegate-task', [task]);

    expect(start).toHaveBeenCalledTimes(2);
    expect(new Set(start.mock.calls.map(([r]) => r.idempotencyKey)).size).toBe(
      1
    );
    expect(start.mock.calls[0]?.[0]).toMatchObject({
      agentId: 'agent-a',
      taskId: task.id,
    });
    expect(update).toHaveBeenCalledWith(task.id, { status: 'in progress' });
    // The agent is never set as assignee: agent_trigger would start a second run.
    expect(
      update.mock.calls.every(([, change]) => !('assigneeId' in change))
    ).toBe(true);
  });

  it('applies live status from host events and keeps terminal status', async () => {
    const { testHost } = setup();
    await testHost.activate();
    await testHost.emit({
      name: 'session.updated',
      payload: { sessionId: 's-1', status: 'event:closed' },
    });
    await testHost.emit({
      name: 'session.updated',
      payload: { sessionId: 's-1', status: 'event:acp_ready' },
    });
    expect(runStore.get()?.status['s-1']).toBe('completed');
  });

  it('delegate-current-task uses the last opened task', async () => {
    const { testHost, task, start } = setup();
    await testHost.activate();
    await testHost.emit({
      name: 'object.opened',
      payload: { type: 'task', id: task.id },
    });
    await testHost.runCommand('delegate-current-task');
    expect(start.mock.calls[0]?.[0].taskId).toBe(task.id);
  });

  it('refuses delegation after sessions.start is revoked and starts nothing', async () => {
    const { testHost, task, start } = setup();
    await testHost.activate();
    await testHost.revoke('sessions.start');
    await expect(
      testHost.runObjectAction('delegate-task', [task])
    ).rejects.toMatchObject({
      code: 'permission_denied',
      capability: 'sessions.start',
    });
    expect(start).not.toHaveBeenCalled();
  });

  it('a missing preset starts nothing', async () => {
    const { testHost, task, start } = setup({ presets: [] });
    await testHost.activate();
    await testHost.runObjectAction('delegate-task', [task]);
    expect(start).not.toHaveBeenCalled();
    expect(
      testHost
        .calls()
        .some(
          (c) =>
            c.method === 'ui.toast' && c.args[0] === 'error_preset_not_found'
        )
    ).toBe(true);
  });

  it('open result beside fails with session_not_attached when the task has no run', async () => {
    const { testHost, task } = setup();
    await testHost.activate();
    await expect(
      testHost.runObjectAction('open-result-beside', [task])
    ).rejects.toMatchObject({
      code: 'session_not_attached',
    });
  });

  it('a profile where the package is off exposes no contribution', async () => {
    const { testHost, task, start } = setup();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    await expect(
      testHost.runObjectAction('delegate-task', [task])
    ).rejects.toMatchObject({ code: 'deactivated' });
    expect(await testHost.emit({ name: 'session.updated', payload: {} })).toBe(
      0
    );
    expect(start).not.toHaveBeenCalled();
  });

  it('disable removes every contribution and listener; runs and tasks stay', async () => {
    const { testHost, task, update, sessions } = setup();
    await testHost.activate();
    await testHost.runObjectAction('delegate-task', [task]);
    const updatesBefore = update.mock.calls.length;

    await testHost.deactivate();

    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(runStore.get()).toBeUndefined();
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: 's-1', status: 'x' },
      })
    ).toBe(0);
    await expect(
      testHost.runCommand('delegate-current-task')
    ).rejects.toMatchObject({ code: 'deactivated' });
    expect(update.mock.calls.length).toBe(updatesBefore);
    expect(sessions.size).toBe(1);

    await testHost.activate();
    await testHost.runObjectAction('delegate-task', [task]);
    expect(sessions.size).toBe(1);
  });

  it('persists delegation presets in host.storage and prefers them over settings fallback', async () => {
    const { host, store } = makeUiHost({
      settings: { 'delegation-presets': [PRESET] },
    });
    const saved = await saveStoredPresets(host, [
      { name: 'Implement', agentId: 'agent-b', instructions: 'Ship it.' },
    ]);
    expect(saved).toHaveLength(1);
    expect(store.has(PRESETS_STORAGE_KEY)).toBe(true);
    expect((await loadStoredPresets(host))?.[0]?.name).toBe('Implement');
    expect((await resolvePresets(host))[0]?.agentId).toBe('agent-b');

    const ui = render(() => PresetsPage({ host }));
    await Promise.resolve();
    await Promise.resolve();
    expect(ui.container.textContent).toContain('Implement');
    expect(
      ui.container.querySelectorAll('button, input, select, textarea').length
    ).toBe(0);
    ui.unmount();
  });

  it('renders task-filtered linked runs and slots with zero raw HTML controls', async () => {
    const list = vi.fn(async (filter?: { taskId?: string }) => {
      if (filter?.taskId !== 't-1') return [];
      return [
        {
          ref: { type: 'agent-session' as const, id: 's-10', title: 'Run 10' },
          status: 'turn_finished',
          taskId: 't-1',
        },
        {
          ref: { type: 'agent-session' as const, id: 's-11', title: 'Run 11' },
          status: 'closed',
          taskId: 't-1',
        },
      ];
    });
    const { host } = makeUiHost({ list });
    const target: ObjectRef<'task'> = {
      type: 'task',
      id: 't-1',
      title: 'Fix bug',
    };

    const panel = render(() => TaskRunsPanel({ host, target }));
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(list).toHaveBeenCalledWith({ taskId: 't-1', limit: 20 });
    expect(panel.container.textContent).toContain('Run 10');
    expect(
      panel.container.querySelectorAll('button, input, select, textarea').length
    ).toBe(0);
    panel.unmount();

    const rowBadge = render(() =>
      TaskRowBadgeSlot({
        host,
        slot: 'entity-row-badge',
        props: { target },
      })
    );
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(rowBadge.container.textContent).toContain('status_idle');
    rowBadge.unmount();

    const cardSlot = render(() =>
      TaskCardSlot({
        host,
        slot: 'task-card',
        props: { target },
      })
    );
    await Promise.resolve();
    await Promise.resolve();
    await Promise.resolve();
    expect(cardSlot.container.textContent).toContain('Fix bug');
    expect(cardSlot.container.textContent).toContain('badge_runs_count 2');
    expect(
      cardSlot.container.querySelectorAll('button, input, select, textarea')
        .length
    ).toBe(0);
    cardSlot.unmount();
  });
});
