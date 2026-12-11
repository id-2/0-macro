import type {
  ExtensionManifest,
  ObjectRef,
  SessionSnapshot,
  TaskSnapshot,
} from '@macro-inc/extension-sdk';
import { createTestHost, fixtureRef } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it, vi } from 'vitest';
import { runStore } from './core/run-store';
import module from './index';
import manifestJson from './rox-extension.json';

const manifest = manifestJson as unknown as ExtensionManifest;
const PRESET = {
  name: 'Review',
  agentId: 'agent-a',
  instructions: 'Check the spec.',
};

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
      'sessions.list': (async () => [...sessions.values()]) as never,
    },
  });
  return { testHost, task, start, update, sessions };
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
});
