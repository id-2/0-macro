import type {
  QuickActionHandlers,
  QuickActionKey,
} from '@app/components/app/section-quick-bar/types';
import type { TasksViewContext } from './tasks-view-context';
import type { TasksViewState } from './types';

/** Which quick actions the list already shows the result of. */
export function pressedTaskQuickActions(
  state: Pick<TasksViewState, 'tab' | 'dueDate' | 'layout' | 'groupBy'>
): Partial<Record<QuickActionKey, boolean>> {
  return {
    'filter-today': state.tab === 'my-tasks' && state.dueDate?.type === 'today',
    'filter-overdue': state.dueDate?.type === 'overdue',
    'view-board': state.layout === 'board' && state.groupBy === 'status',
  };
}

/** Makes the actions toggles: a pressed one takes back what it set. */
export function taskQuickToggles(
  view: Pick<TasksViewContext, 'setState' | 'state'>,
  actions: QuickActionHandlers
): QuickActionHandlers {
  const clearDate = () => view.setState('dueDate', undefined);
  const undo: QuickActionHandlers = {
    'filter-today': clearDate,
    'filter-overdue': clearDate,
    'view-board': () => view.setState('layout', 'list'),
  };
  const toggled: QuickActionHandlers = { ...actions };
  for (const key of ['filter-today', 'filter-overdue', 'view-board'] as const) {
    const run = actions[key];
    if (!run) continue;
    toggled[key] = () =>
      (pressedTaskQuickActions(view.state)[key] ? undo[key] : run)?.();
  }
  return toggled;
}
