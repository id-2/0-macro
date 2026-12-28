import {
  ContentScaleDropdown,
  ListFilterDropdown,
  ListGroupDropdown,
  ListSortDropdown,
  useViewControlHotkeys,
} from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import GanttIcon from '@icon/system/regular/chart-gantt.svg';
import BoardIcon from '@icon/system/regular/kanban.svg';
import ListIcon from '@icon/system/regular/list-bullets.svg';
import TreeIcon from '@icon/system/regular/tree-structure.svg';
import { useStartDateEnabled } from '@property/hooks/useStartDateEnabled';
import { ButtonGroup, cn } from '@ui';
import { tourTarget } from '@ui/components/Tour';
import { createSignal, type JSX, Show } from 'solid-js';
import { taskGroupOptions, taskSortOptions } from '../constants';
import { TASK_BOARD_GROUP_OPTIONS } from '../core/task-board';
import { useTaskFilters } from '../filters/use-task-filters';
import { useTasksView } from '../tasks-view-context';
import { TASKS_TOUR } from '../tour';
import { TasksFilterDrawer } from './TasksFilterDrawer';
import { TasksViewMenu } from './TasksViewMenu';
import { TaskDueDateRangeDialog } from './task-due-date-range-dialog';

export type TasksControlsProps = {
  /** On touch, the filter trigger sits in an in-flow header row. */
  inline?: boolean;
  /** Names the layouts beside their icons. */
  layoutLabels?: boolean;
  /** Names the current sort and grouping beside their icons. */
  optionLabels?: boolean;
  /** Hides the layout switch (List, Board, Tree, Gantt) when the header has no room. */
  hideLayout?: boolean;
  /** Hides the view options (sort and group, or the Display menu) when the header has no room. */
  hideViewOptions?: boolean;
};

export function TasksControls(props: TasksControlsProps) {
  return (
    <Show
      when={!isTouchDevice()}
      fallback={
        <>
          <TasksFilterDrawer inline={props.inline} />
          <TasksViewMenu inline={props.inline} />
        </>
      }
    >
      <DesktopTasksControls
        layoutLabels={props.layoutLabels}
        optionLabels={props.optionLabels}
        hideLayout={props.hideLayout}
        hideViewOptions={props.hideViewOptions}
      />
    </Show>
  );
}

function LayoutButton(props: {
  label: string;
  icon: JSX.Element;
  pressed: boolean;
  showLabel?: boolean;
  onClick: () => void;
}) {
  return (
    <ButtonGroup.Button
      aria-label={props.label}
      tooltip={props.showLabel ? undefined : props.label}
      variant="ghost"
      size={props.showLabel ? 'md' : 'icon-md'}
      aria-pressed={props.pressed}
      onClick={() => props.onClick()}
    >
      {props.icon}
      <Show when={props.showLabel}>
        <span class="whitespace-nowrap">{props.label}</span>
      </Show>
    </ButtonGroup.Button>
  );
}

function DesktopTasksControls(props: Omit<TasksControlsProps, 'inline'>) {
  const startDates = useStartDateEnabled();
  const panel = useSplitPanelOrThrow();
  const {
    state,
    setPrimarySort,
    setState,
    ganttEnabled,
    treeEnabled,
    columns,
  } = useTasksView();
  const filters = useTaskFilters();
  // `sort` is the menu that holds the sort: the Sort dropdown, or the Display
  // menu that replaces it with `enable-task-columns`.
  const [openMenu, setOpenMenu] = createSignal<'filters' | 'sort'>();
  let filterTrigger: HTMLButtonElement | undefined;
  let sortTrigger: HTMLButtonElement | undefined;

  const handleMenuOpenChange =
    (menu: 'filters' | 'sort') => (open: boolean) => {
      setOpenMenu((current) => {
        if (open) return menu;
        return current === menu ? undefined : current;
      });
    };
  const isSearching = () => !!state.search.trim();

  useViewControlHotkeys({
    scopeId: panel.splitHotkeyScope,
    enabled: panel.isPanelActive,
    filter: {
      description: () => t('tasksView.filterTasks'),
      run: () => {
        if (!filterTrigger) return false;

        setOpenMenu('filters');
        return true;
      },
    },
    sort: {
      description: () => t('tasksView.sortTasks'),
      // A sort menu hidden with the header's view options has no trigger to
      // open beside. The Display menu stays during a search; the dropdown goes.
      condition: () =>
        !props.hideViewOptions && (columns.flag() || !isSearching()),
      run: () => {
        if (!sortTrigger) return false;

        setOpenMenu('sort');
        return true;
      },
    },
  });

  const primarySort = () => state.sort[0]?.id ?? 'updated_at';

  const groupOptions = () => {
    if (state.layout !== 'board') {
      return taskGroupOptions(startDates());
    }

    return TASK_BOARD_GROUP_OPTIONS;
  };

  return (
    <>
      <HeaderActionGroup label={t('tasksView.taskFilters')} size="md">
        <div class="shrink-0" ref={tourTarget(TASKS_TOUR.filter)}>
          <ListFilterDropdown
            grouped
            size={filters.activeCount() ? 'md' : 'icon-md'}
            label={t('tasksView.filterTasks')}
            activeCount={filters.activeCount()}
            groups={filters.groups()}
            open={openMenu() === 'filters'}
            onOpenChange={handleMenuOpenChange('filters')}
            triggerRef={(element) => (filterTrigger = element)}
            isSelected={filters.isSelected}
            selectedIds={filters.selectedIds}
            onSelectionChange={filters.setSelected}
            onClear={filters.activeCount() ? filters.clear : undefined}
            aiFilter={{
              placeholder: t('tasksView.filterWithAi'),
              onSubmit: filters.applyDescription,
            }}
          />
        </div>
      </HeaderActionGroup>
      {/* Wrappers the header's row keeps, so hiding a group never adds or removes a child. */}
      <Show
        when={!columns.flag()}
        fallback={
          <div class={cn('contents', props.hideViewOptions && 'hidden')}>
            <HeaderActionGroup label={t('viewMenus.taskDisplay')} size="md">
              <TasksViewMenu
                grouped
                size="icon-md"
                open={openMenu() === 'sort'}
                onOpenChange={handleMenuOpenChange('sort')}
                triggerRef={(element) => (sortTrigger = element)}
              />
              <ContentScaleDropdown grouped />
            </HeaderActionGroup>
          </div>
        }
      >
        <div class={cn('contents', props.hideLayout && 'hidden')}>
          <HeaderActionGroup label={t('tasksView.taskLayout')} size="md">
            <LayoutButton
              label={t('viewMenus.layoutList')}
              icon={<ListIcon class="size-4" />}
              pressed={state.layout === 'list'}
              showLabel={props.layoutLabels}
              onClick={() => setState('layout', 'list')}
            />
            <LayoutButton
              label={t('viewMenus.layoutBoard')}
              icon={<BoardIcon class="size-4" />}
              pressed={state.layout === 'board'}
              showLabel={props.layoutLabels}
              onClick={() => setState('layout', 'board')}
            />
            <Show when={treeEnabled()}>
              <LayoutButton
                label={t('tasksView.layoutTree')}
                icon={<TreeIcon class="size-4" />}
                pressed={state.layout === 'tree'}
                showLabel={props.layoutLabels}
                onClick={() => setState('layout', 'tree')}
              />
            </Show>
            <Show when={ganttEnabled()}>
              <LayoutButton
                label={t('viewMenus.layoutGantt')}
                icon={<GanttIcon class="size-4" />}
                pressed={state.layout === 'gantt'}
                showLabel={props.layoutLabels}
                onClick={() => setState('layout', 'gantt')}
              />
            </Show>
          </HeaderActionGroup>
        </div>
        <div class={cn('contents', props.hideViewOptions && 'hidden')}>
          <HeaderActionGroup label={t('tasksView.taskViewOptions')} size="md">
            <Show when={!isSearching()}>
              <ListSortDropdown
                grouped
                size="icon-md"
                label={t('tasksView.sortTasks')}
                value={primarySort()}
                options={taskSortOptions(startDates())}
                open={openMenu() === 'sort'}
                onChange={setPrimarySort}
                onOpenChange={handleMenuOpenChange('sort')}
                triggerRef={(element) => (sortTrigger = element)}
              />
            </Show>
            <ListGroupDropdown
              grouped
              showValue={props.optionLabels}
              size="icon-md"
              label={t('viewMenus.groupBy')}
              value={state.groupBy}
              options={groupOptions()}
              onChange={(groupBy) => setState('groupBy', groupBy)}
            />
            <ContentScaleDropdown grouped />
          </HeaderActionGroup>
        </div>
      </Show>
      <TaskDueDateRangeDialog
        value={filters.customRange()}
        onChange={filters.setCustomRange}
        onApply={filters.applyCustomRange}
      />
    </>
  );
}
