// SolidJS views for `rox.activity-board` (B14).

import type { ComponentProps } from '@macro-inc/extension-sdk';
import { createSignal, For, type JSX, onCleanup, Show } from 'solid-js';
import {
  type BoardState,
  computeFreshness,
  createBoardState,
  groupCardsByProject,
} from './model';

let activeBoard: BoardState = createBoardState();
const listeners = new Set<() => void>();

export const getBoardState = () => activeBoard;
export const resetBoardState = () => {
  activeBoard = createBoardState();
  listeners.clear();
};
export const subscribeBoard = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export const notifyBoard = () => {
  for (const fn of listeners) fn();
};
export const boardListenerCount = () => listeners.size;

export function ActivityBoardPanel(
  props: ComponentProps & { nowMs?: () => number }
): JSX.Element {
  const [tick, setTick] = createSignal(0);
  onCleanup(subscribeBoard(() => setTick((n) => n + 1)));
  const staleAfter = () =>
    Number(props.host.settings.get<number>('stale-after-seconds') ?? 60);
  const freshness = () => {
    tick();
    return computeFreshness(
      activeBoard,
      props.nowMs ? props.nowMs() : Date.now(),
      staleAfter()
    );
  };
  const groups = () => {
    tick();
    return groupCardsByProject(activeBoard);
  };

  return (
    <div class="flex flex-col gap-2 p-2" data-testid="activity-board-panel">
      <div data-testid="activity-board-freshness">
        <Show
          when={freshness().state === 'stale'}
          fallback={
            <span>
              {props.host.ui.t(
                freshness().state === 'recovering'
                  ? 'freshness_recovering'
                  : 'freshness_live'
              )}
            </span>
          }
        >
          <span>
            {props.host.ui.t('freshness_stale', {
              time: new Date(
                (freshness() as { state: 'stale'; sinceMs: number }).sinceMs
              ).toISOString(),
            })}
          </span>
        </Show>
      </div>
      <Show
        when={groups().length > 0}
        fallback={<p>{props.host.ui.t('ui_empty')}</p>}
      >
        <For each={groups()}>
          {(group) => (
            <section data-testid={`project-group-${group.projectId}`}>
              <h4>{group.projectName}</h4>
              <ul>
                <For each={group.cards}>
                  {(card) => (
                    <li data-testid={`card-${card.sessionId}`}>
                      <span>{card.title}</span> —{' '}
                      <span>{props.host.ui.t(`column_${card.column}`)}</span> —{' '}
                      <span>{card.executorId}</span> (
                      {props.host.ui.t(`executor_${card.executorHealth}`)})
                    </li>
                  )}
                </For>
              </ul>
            </section>
          )}
        </For>
      </Show>
    </div>
  );
}

export function SessionBoardPanel(props: ComponentProps): JSX.Element {
  return <ActivityBoardPanel host={props.host} target={props.target} />;
}

export function ActivityBoardSettingsPage(props: ComponentProps): JSX.Element {
  return (
    <div data-testid="activity-board-settings">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>{props.host.ui.t('help_overview')}</p>
    </div>
  );
}
