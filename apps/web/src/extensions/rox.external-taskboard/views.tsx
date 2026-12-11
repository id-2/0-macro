// SolidJS views for `rox.external-taskboard` (B19): List & Kanban Board layouts + Sync indicator.

import type { ComponentProps } from '@macro-inc/extension-sdk';
import {
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import { groupKanban, loadCachedBoard, type StatusCategory } from './model';

const CATEGORIES: readonly StatusCategory[] = [
  'backlog',
  'todo',
  'in_progress',
  'in_review',
  'done',
];
const listeners = new Set<() => void>();

export const subscribeTaskboard = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyTaskboard = () => {
  for (const fn of listeners) fn();
};
export const clearTaskboardListeners = () => {
  listeners.clear();
};
export const taskboardListenerCount = () => listeners.size;

export function ExternalBoardPanel(props: ComponentProps): JSX.Element {
  const projectId = () => props.target?.id ?? 'default';
  const defaultLayout = () =>
    props.host.settings.get<string>('default-layout') === 'list'
      ? 'list'
      : 'board';
  const [layout, setLayout] = createSignal<'list' | 'board'>(defaultLayout());
  const [data, { refetch }] = createResource(projectId, (pid) =>
    loadCachedBoard(props.host, pid)
  );
  onCleanup(
    subscribeTaskboard(async () => {
      await refetch();
    })
  );

  const columns = () => groupKanban(data()?.items ?? []);

  return (
    <div class="flex flex-col gap-2 p-2" data-testid="external-taskboard-panel">
      <div class="flex items-center gap-2">
        <button
          type="button"
          data-testid="layout-list-btn"
          onClick={() => setLayout('list')}
        >
          {props.host.ui.t('layout_list')}
        </button>
        <button
          type="button"
          data-testid="layout-board-btn"
          onClick={() => setLayout('board')}
        >
          {props.host.ui.t('layout_board')}
        </button>
        <span data-testid="taskboard-sync-status">
          {data()?.syncState
            ? props.host.ui.t(`status_${data()!.syncState!.status}`, {
                count: data()!.syncState!.itemsLoaded,
                pages: data()!.syncState!.pagesDone,
              })
            : props.host.ui.t('status_idle')}
        </span>
      </div>

      <Show
        when={(data()?.items.length ?? 0) > 0}
        fallback={<p>{props.host.ui.t('ui_empty')}</p>}
      >
        <Show
          when={layout() === 'board'}
          fallback={
            <ul data-testid="taskboard-list-view">
              <For each={data()?.items}>
                {(item) => (
                  <li>
                    <span>{item.externalId}</span>: <span>{item.title}</span> (
                    {item.statusId})
                  </li>
                )}
              </For>
            </ul>
          }
        >
          <div class="flex gap-2" data-testid="taskboard-kanban-view">
            <For each={CATEGORIES}>
              {(cat) => (
                <section data-testid={`kanban-col-${cat}`}>
                  <h4>{props.host.ui.t(`category_${cat}`)}</h4>
                  <ul>
                    <For each={columns()[cat]}>
                      {(item) => (
                        <li>
                          <span>{item.externalId}</span>:{' '}
                          <span>{item.title}</span>
                        </li>
                      )}
                    </For>
                  </ul>
                </section>
              )}
            </For>
          </div>
        </Show>
      </Show>
    </div>
  );
}

export function TaskboardSettingsPage(props: ComponentProps): JSX.Element {
  return (
    <div data-testid="external-taskboard-settings">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}
