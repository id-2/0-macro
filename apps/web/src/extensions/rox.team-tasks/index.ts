/**
 * rox.team-tasks web module. Loaded only on activation (first action, command,
 * panel render or host event); the host registers every contribution from
 * rox-extension.json and removes them on disable.
 */
import {
  defineExtension,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import { delegate, latestRun, resolvePresets } from './core/delegate';
import { ExtensionHostError, teamTasksHost } from './core/host-ports';
import { runStatusOf } from './core/lifecycle';
import { runStore } from './core/run-store';
import manifest from './rox-extension.json';
import { PresetsPage } from './views/presets-page';
import { TaskRunsPanel } from './views/task-runs-panel';
import { TaskCardSlot, TaskRowBadgeSlot } from './views/task-slots';

/** The task the user opened last in this activation; the command and attach act on it. */
let lastTask: ObjectRef<'task'> | undefined;

async function delegateWithDefault(
  host: Host,
  task: ObjectRef<'task'>,
  key: string
) {
  const preset = (await resolvePresets(host))[0];
  if (!preset) {
    host.ui.toast('error_preset_not_found');
    return;
  }
  await delegate(host, task, preset.name, key);
  host.ui.toast('toast_delegated', { preset: preset.name });
  await host.ui.open('task-runs', task);
}

export default defineExtension(manifest, {
  activate() {
    runStore.open();
  },
  deactivate() {
    runStore.close();
    lastTask = undefined;
  },
  handlers: {
    delegateTask: async (host: Host, objects: ObjectRef[]) => {
      const task = objects[0];
      if (task?.type !== 'task') return;
      await delegateWithDefault(
        host,
        task as ObjectRef<'task'>,
        `action:${task.id}`
      );
    },
    delegateCurrentTask: async (host: Host) => {
      if (!lastTask) {
        host.ui.toast('error_no_current_task');
        return;
      }
      await delegateWithDefault(host, lastTask, `command:${lastTask.id}`);
    },
    attachToTask: async (host: Host, objects: ObjectRef[]) => {
      const session = objects[0];
      if (session?.type !== 'agent-session' || !lastTask) {
        host.ui.toast('error_no_current_task');
        return;
      }
      await teamTasksHost(host).sessions.setTask({
        sessionId: session.id,
        taskId: lastTask.id,
      });
      host.ui.toast('toast_attached');
    },
    openResultBeside: async (host: Host, objects: ObjectRef[]) => {
      const task = objects[0];
      if (task?.type !== 'task') return;
      const run = await latestRun(host, task.id);
      if (!run) throw new ExtensionHostError('session_not_attached');
      await teamTasksHost(host).ui.openBeside(run.ref, task);
    },
    onHostEvent: (_host: Host, event: HostEvent) => {
      const payload = event.payload as {
        sessionId?: string;
        status?: string;
        type?: string;
        id?: string;
      };
      if (
        event.name === 'session.updated' &&
        payload.sessionId &&
        payload.status
      ) {
        runStore.get()?.apply(payload.sessionId, runStatusOf(payload.status));
      } else if (
        event.name === 'object.opened' &&
        payload.type === 'task' &&
        payload.id
      ) {
        lastTask = {
          type: 'task',
          id: payload.id,
          title: event.subject?.title ?? '',
        };
      }
    },
    taskRunsPanel: TaskRunsPanel,
    presetsPage: PresetsPage,
    taskRowBadgeSlot: TaskRowBadgeSlot,
    taskCardSlot: TaskCardSlot,
  },
});
