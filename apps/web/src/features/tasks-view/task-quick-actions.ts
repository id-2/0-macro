import type { QuickActionHandlers } from '@app/components/app/section-quick-bar/types';
import type { TasksViewContext } from './tasks-view-context';

/**
 * The Tasks view's own quick actions; New task comes from the bar itself.
 * Touch screens show only the list, so they get no board action.
 */
export function taskQuickActions(
  view: Pick<TasksViewContext, 'setState' | 'setTab'>,
  options: { board: boolean }
): QuickActionHandlers {
  return {
    'filter-today': () =>
      view.setTab('my-tasks', { dueDate: { type: 'today' } }),
    'filter-overdue': () => view.setState('dueDate', { type: 'overdue' }),
    ...(options.board && {
      'view-board': () => view.setState('layout', 'board'),
    }),
  };
}
