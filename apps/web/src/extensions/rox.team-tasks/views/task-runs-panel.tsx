/** Side panel on a task: linked agent runs, live status, open beside, detach. */
import type { ComponentProps, SessionSnapshot } from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';
import { teamTasksHost } from '../core/host-ports';
import { runStatusOf } from '../core/lifecycle';
import { runStore } from '../core/run-store';

export function TaskRunsPanel(props: ComponentProps) {
  const t = (key: string) => props.host.ui.t(key);
  const taskId = () =>
    props.target?.type === 'task' ? props.target.id : undefined;
  const [runs, { refetch }] = createResource(taskId, (id) =>
    props.host.data.sessions.list({ taskId: id, limit: 20 })
  );
  const status = (run: SessionSnapshot) =>
    runStore.get()?.status[run.ref.id] ?? runStatusOf(run.status);

  const openBeside = async (run: SessionSnapshot) => {
    if (!props.target) return;
    await teamTasksHost(props.host).ui.openBeside(run.ref, props.target);
  };
  const detach = async (run: SessionSnapshot) => {
    await teamTasksHost(props.host).sessions.setTask({
      sessionId: run.ref.id,
      taskId: null,
    });
    await refetch();
  };

  return (
    <section aria-label={t('panel_task_runs')}>
      <Show
        when={(runs() ?? []).length > 0}
        fallback={<p>{t('panel_empty')}</p>}
      >
        <ul>
          <For each={runs()}>
            {(run) => (
              <li data-session-id={run.ref.id}>
                <span>{run.ref.title}</span>
                <span data-testid="run-status">
                  {t(`status_${status(run)}`)}
                </span>
                <button
                  type="button"
                  onClick={async () => {
                    await openBeside(run);
                  }}
                >
                  {t('action_open_result_beside')}
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    await detach(run);
                  }}
                >
                  {t('action_detach')}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}
