// SolidJS views for `rox.activity-board` (B14).

import type { ComponentProps, Host, SessionSnapshot } from '@rox-one/extension-sdk';
import {
  createEffect,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  type ActivityCard,
  applyBoardEvent,
  type BoardColumn,
  type BoardState,
  computeFreshness,
  createBoardState,
  groupCardsByProject,
} from './model';

function hydrateColumn(status?: string): BoardColumn {
  switch (status) {
    case 'failed':
    case 'error':
      return 'failed';
    case 'waiting':
      return 'attention';
    case 'done':
    case 'completed':
    case 'closed':
    case 'idle':
      return 'completed';
    default:
      return 'working';
  }
}

async function hydrateBoardFromHost(host: Host, nowMs: number): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read')) {
    return;
  }
  const listFn = host.data?.sessions?.list;
  if (!listFn) return;
  try {
    const sessions = await listFn({ limit: 50 });
    if (host.context.signal.aborted || !Array.isArray(sessions)) return;
    let changed = false;
    for (const session of sessions) {
      const extra = session as SessionSnapshot & {
        model?: string;
        modifiedAt?: string;
      };
      const seq =
        (extra.modifiedAt ? Date.parse(extra.modifiedAt) : Number.NaN) || 1;
      const rawTitle = session.ref.title ?? session.ref.id;
      const card: ActivityCard = {
        sessionId: session.ref.id,
        projectId: session.taskId ?? 'workspace',
        projectName: session.taskId ? session.taskId : 'Rox',
        title:
          host.context.locale === 'ru' && rawTitle === 'Agent Session'
            ? 'Сессия агента'
            : rawTitle,
        executorId: extra.model ?? 'Rox',
        executorHealth: session.status === 'failed' ? 'offline' : 'connected',
        column: hydrateColumn(session.status),
        sequence: Number.isFinite(seq) ? seq : 1,
      };
      if (
        applyBoardEvent(
          activeBoard,
          `hydrate:${session.ref.id}:${card.sequence}:${card.column}`,
          card,
          nowMs
        )
      ) {
        changed = true;
      }
    }
    if (changed) notifyBoard();
  } catch {
    // Keep existing board state if host call is unavailable.
  }
}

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
  createEffect(() => {
    hydrateBoardFromHost(
      props.host,
      props.nowMs ? props.nowMs() : Date.now()
    ).catch(() => {});
  });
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
