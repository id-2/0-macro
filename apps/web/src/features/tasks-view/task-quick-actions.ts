import type { QuickActionHandlers } from '@app/components/app/section-quick-bar/types';
import { batch } from 'solid-js';
import { reconcile } from 'solid-js/store';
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
    // Replaces a custom range; a plain set would keep its start and end.
    'filter-overdue': () =>
      view.setState('dueDate', reconcile({ type: 'overdue' })),
    ...(options.board && {
      // A board keeps the list's grouping, so the status board sets its own.
      'view-board': () =>
        batch(() => {
          view.setState('groupBy', 'status');
          view.setState('layout', 'board');
        }),
    }),
  };
}
