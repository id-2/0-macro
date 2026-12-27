import { ActiveFilters } from '@app/components/view-shell';
import { taskResultCount } from '../core/task-result-count';
import { useTaskFilters } from '../filters/use-task-filters';
import { useTasksView } from '../tasks-view-context';

/** What the task list is filtered by, and how many tasks that leaves. */
export function TaskActiveFilters(props: { focusList: () => void }) {
  const { source, state } = useTasksView();
  const filters = useTaskFilters();
  const count = () => {
    // While new rows load the list keeps the old ones, so a number now is wrong.
    if (source.isLoading() || source.boardLoading?.() || source.error())
      return undefined;
    return taskResultCount((source.boardRows ?? source.items)(), {
      repeats: state.groupBy === 'assignee',
      hasMore: source.hasMore(),
    });
  };
  return (
    <ActiveFilters
      filters={filters.activeFilters()}
      count={count()}
      onClear={filters.clear}
      onEmptied={props.focusList}
    />
  );
}
