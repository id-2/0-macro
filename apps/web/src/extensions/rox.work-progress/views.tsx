// Rendered contributions of `rox.work-progress`: the side panel on an agent
// session, the chat card of the two write tools, and the settings page. Each
// receives `host` from the extension host and imports nothing from the app.

import type {
  ChatCardProps,
  ComponentProps,
  Host,
} from '@macro-inc/extension-sdk';
import { createResource, For, type JSX, onCleanup, Show } from 'solid-js';
import {
  depths,
  loadProgress,
  type Measure,
  measure,
  parseIntervals,
  type Task,
  type TaskStatus,
} from './model';
import { subscribeRefresh } from './refresh';

const statusKey = (status: TaskStatus) => `ui_status_${status}`;

function Bar(props: { host: Host; measure: Measure | undefined }): JSX.Element {
  const percent = () => Math.floor((props.measure?.progress ?? 0) * 100);
  return (
    <div class="flex flex-col gap-1">
      <div
        class="h-1.5 w-full overflow-hidden rounded bg-edge"
        role="progressbar"
        aria-label={props.host.ui.t('panel_progress')}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent()}
      >
        <div class="h-full bg-accent" style={{ width: `${percent()}%` }} />
      </div>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('ui_progress', {
          done: props.measure?.done ?? 0,
          total: props.measure?.total ?? 0,
        })}
        {' · '}
        {props.host.ui.t('ui_percent', { percent: percent() })}
      </span>
    </div>
  );
}

function TaskList(props: { host: Host; tasks: readonly Task[] }): JSX.Element {
  const measures = () => measure(props.tasks);
  const depth = () => depths(props.tasks);
  return (
    <ul class="flex flex-col gap-0.5 text-sm" data-testid="work-progress-tasks">
      <For each={props.tasks.filter((t) => t.status !== 'retired')}>
        {(task) => (
          <li
            class="flex items-center gap-2"
            style={{ 'padding-left': `${(depth().get(task.id) ?? 0) * 12}px` }}
          >
            <span
              class="text-xs text-ink-muted"
              role="img"
              aria-label={props.host.ui.t(statusKey(task.status))}
              title={props.host.ui.t(statusKey(task.status))}
            >
              {task.status === 'done'
                ? '✓'
                : task.status === 'active'
                  ? '●'
                  : task.status === 'blocked'
                    ? '!'
                    : '○'}
            </span>
            {/* Task titles are agent text: rendered as text, never as markup. */}
            <span class="truncate">{task.title}</span>
            <span class="ml-auto text-xs text-ink-muted">
              {Math.floor((measures().get(task.id)?.progress ?? 0) * 100)}%
            </span>
          </li>
        )}
      </For>
    </ul>
  );
}

/** Side panel section on an `agent-session` object: task tree and reports. */
export function ProgressPanel(props: ComponentProps): JSX.Element {
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [view, { refetch }] = createResource(sessionId, (id) =>
    loadProgress(props.host, id)
  );
  onCleanup(
    subscribeRefresh(async (id) => {
      if (id === sessionId()) await refetch();
    })
  );
  return (
    <Show
      when={sessionId()}
      fallback={
        <p class="text-sm">{props.host.ui.t('ui_open_session_first')}</p>
      }
    >
      <Show
        when={!view.error}
        fallback={<p class="text-sm">{props.host.ui.t('error_not_found')}</p>}
      >
        <Show
          when={(view()?.tasks.length ?? 0) > 0}
          fallback={<p class="text-sm">{props.host.ui.t('ui_empty')}</p>}
        >
          <div class="flex flex-col gap-3" data-testid="work-progress-panel">
            <Bar host={props.host} measure={view()?.measures.get(null)} />
            <TaskList host={props.host} tasks={view()?.tasks ?? []} />
            <section class="flex flex-col gap-1">
              <h4 class="text-xs font-medium">
                {props.host.ui.t('ui_reports')}
              </h4>
              <Show
                when={(view()?.reports.length ?? 0) > 0}
                fallback={
                  <p class="text-xs">{props.host.ui.t('ui_no_reports')}</p>
                }
              >
                <For each={view()?.reports}>
                  {(report) => (
                    <article class="text-xs">
                      <div class="text-ink-muted">
                        {props.host.ui.t('ui_report_period', {
                          level: report.level + 1,
                          start: new Date(report.start).toLocaleTimeString(
                            props.host.context.locale
                          ),
                          end: new Date(report.end).toLocaleTimeString(
                            props.host.context.locale
                          ),
                        })}
                      </div>
                      {/* Model output: plain text. */}
                      <p class="whitespace-pre-wrap">{report.text}</p>
                    </article>
                  )}
                </For>
              </Show>
            </section>
          </div>
        </Show>
      </Show>
    </Show>
  );
}

/** Result of `progress-plan` and `progress-update`, as returned by the server module. */
interface ToolSummary {
  readonly progress: number;
  readonly done: number;
  readonly total: number;
  readonly changed: number;
  readonly tasks: readonly Task[];
}

const isSummary = (value: unknown): value is ToolSummary =>
  typeof value === 'object' &&
  value !== null &&
  Array.isArray((value as { tasks?: unknown }).tasks);

/** Chat card of the two write tools: bar plus the tree, from the tool result only. */
export function ProgressCard(props: ChatCardProps): JSX.Element {
  return (
    <Show when={isSummary(props.result) ? props.result : undefined}>
      {(summary) => (
        <div
          class="flex flex-col gap-2 rounded border border-edge p-2"
          data-testid="work-progress-card"
        >
          <Bar
            host={props.host}
            measure={{
              progress: summary().progress,
              done: summary().done,
              total: summary().total,
            }}
          />
          <TaskList host={props.host} tasks={summary().tasks} />
        </div>
      )}
    </Show>
  );
}

/**
 * Settings page: the host renders the three settings as a form; this page
 * shows whether the interval text is valid and what the package will use.
 */
export function SettingsPage(props: ComponentProps): JSX.Element {
  const text = () => props.host.settings.get<string>('report-intervals') ?? '';
  const parsed = () => parseIntervals(text());
  return (
    <div
      class="flex flex-col gap-1 text-sm"
      data-testid="work-progress-settings"
    >
      <span>{props.host.ui.t('setting_report-intervals_label')}</span>
      <Show
        when={parsed()}
        fallback={
          <span role="alert">{props.host.ui.t('ui_intervals_invalid')}</span>
        }
      >
        {(minutes) => (
          <span class="text-ink-muted">{minutes().join(' · ')}</span>
        )}
      </Show>
      <Show when={!props.host.permissions.has('model.call')}>
        <span class="text-ink-muted">
          {props.host.ui.t('error_permission_denied')}
        </span>
      </Show>
    </div>
  );
}
