import { t } from '@app/lib/i18n';
import type { TaskRun } from '@rox-one/extension-sdk';
import { createSignal, Match, onCleanup, Show, Switch } from 'solid-js';
import type { ExtensionHost } from '../primitives/host';

/**
 * The host's progress line for the on-demand `backgroundTask` run a chat card
 * started under its `callId`: progress and Cancel while it runs, a short note
 * when it failed or was cancelled. Nothing once it is done: the card shows
 * the result. Mounting again finds the same run, so leaving the chat and
 * coming back reconnects to it.
 */
export function TaskRunStatus(props: {
  host: Pick<ExtensionHost, 'taskRun' | 'watchTaskRun' | 'cancelTaskRun'>;
  packageId: string;
  runKey: string;
}) {
  const [run, setRun] = createSignal<TaskRun | undefined>(
    props.host.taskRun(props.packageId, props.runKey)
  );
  onCleanup(
    props.host.watchTaskRun(props.packageId, props.runKey, (next) =>
      setRun(next)
    )
  );
  return (
    <Show when={run()?.state}>
      {(state) => (
        <Switch>
          <Match when={state().status === 'running' && state()}>
            {(running) => {
              const progress = () =>
                'progress' in running() ? running().progress : undefined;
              const label = () =>
                ('label' in running() ? running().label : undefined) ??
                t('extensionHost.taskRunning');
              return (
                <div
                  class="flex items-center gap-2 text-xs text-ink-muted"
                  role="status"
                  data-task-run={props.runKey}
                >
                  <span class="min-w-0 truncate">{label()}</span>
                  {/* Without a reported fraction the bar is indeterminate. */}
                  <Show
                    when={progress()}
                    keyed
                    fallback={
                      <progress
                        class="h-1 w-24 shrink-0"
                        aria-label={label()}
                      />
                    }
                  >
                    {(value) => (
                      <progress
                        class="h-1 w-24 shrink-0"
                        max={1}
                        value={value}
                        aria-label={label()}
                      />
                    )}
                  </Show>
                  <button
                    type="button"
                    class="shrink-0 underline"
                    onClick={() =>
                      props.host.cancelTaskRun(props.packageId, props.runKey)
                    }
                  >
                    {t('extensionHost.taskCancel')}
                  </button>
                </div>
              );
            }}
          </Match>
          <Match when={state().status === 'failed'}>
            <p class="text-xs text-ink-muted" data-task-run={props.runKey}>
              {t('extensionHost.taskFailed')}
            </p>
          </Match>
          <Match when={state().status === 'cancelled'}>
            <p class="text-xs text-ink-muted" data-task-run={props.runKey}>
              {t('extensionHost.taskCancelled')}
            </p>
          </Match>
        </Switch>
      )}
    </Show>
  );
}
