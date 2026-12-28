import { createStore } from 'solid-js/store';
import { describe, expect, it, vi } from 'vitest';
import {
  pressedTaskQuickActions,
  taskQuickToggles,
} from './task-quick-toggles';
import type { TasksViewState } from './types';

const createView = (initial: Partial<TasksViewState>) => {
  const [state, setState] = createStore({
    tab: 'my-tasks',
    layout: 'list',
    groupBy: 'status',
    ...initial,
  } as TasksViewState);
  return { state, setState };
};

describe('task quick toggles', () => {
  it('runs an action that is off and takes back one that is on', () => {
    const view = createView({});
    const run = vi.fn(() => view.setState('dueDate', { type: 'overdue' }));
    const toggle = taskQuickToggles(view, { 'filter-overdue': run });

    toggle['filter-overdue']?.();
    expect(pressedTaskQuickActions(view.state)['filter-overdue']).toBe(true);

    toggle['filter-overdue']?.();
    expect(run).toHaveBeenCalledOnce();
    expect(view.state.dueDate).toBeUndefined();
  });

  it('returns from the status board to the list', () => {
    const view = createView({ layout: 'board' });
    taskQuickToggles(view, { 'view-board': vi.fn() })['view-board']?.();
    expect(view.state.layout).toBe('list');
  });

  it('marks a board only when it groups by status', () => {
    const { state } = createView({ layout: 'board', groupBy: 'priority' });
    expect(pressedTaskQuickActions(state)['view-board']).toBe(false);
  });

  it('marks today only on My tasks', () => {
    const { state } = createView({
      tab: 'team-tasks',
      dueDate: { type: 'today' },
    });
    expect(pressedTaskQuickActions(state)['filter-today']).toBe(false);
  });

  it('leaves out actions the section does not offer', () => {
    expect(taskQuickToggles(createView({}), {})).toEqual({});
  });
});
