import { SectionQuickBarSettings } from '@app/features/settings/components/section-quick-bar-settings';
import { taskQuickActions } from '@app/features/tasks-view/task-quick-actions';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SectionQuickBar } from './SectionQuickBar';
import {
  SECTION_QUICK_META,
  SECTION_QUICK_ORDER,
  SECTION_QUICK_TILES,
} from './section-quick-registry';
import type { SectionQuickStore } from './types';
import {
  SECTION_QUICK_PREFS_KEY,
  useSectionQuickPrefs,
} from './use-section-quick-prefs';

const mocks = vi.hoisted(() => ({
  flagEnabled: true,
  store: new Map<string, SectionQuickStore>(),
}));

vi.mock('@core/constant/featureFlags', async (importOriginal) => {
  const actual =
    await importOriginal<typeof import('@core/constant/featureFlags')>();
  return {
    ...actual,
    enableRoxOverhaulSectionQuickBar: { enabled: true },
    isFeatureEnabled: () => mocks.flagEnabled,
  };
});

vi.mock('@app/preferences/use-preference', () => ({
  usePreference: (key: string, options: { default: SectionQuickStore }) => {
    const initial = mocks.store.get(key) ?? options.default;
    const [value, setValue] = createSignal<SectionQuickStore>(initial);
    return [
      value,
      (
        next:
          | SectionQuickStore
          | ((previous: SectionQuickStore) => SectionQuickStore)
      ) => {
        const result = setValue(next);
        mocks.store.set(key, result);
        return result;
      },
    ];
  },
}));

describe('section-quick-bar registry', () => {
  it('gives every section a label and unique tiles', () => {
    for (const sectionId of SECTION_QUICK_ORDER) {
      expect(SECTION_QUICK_META[sectionId].label.length).toBeGreaterThan(0);
      const tiles = SECTION_QUICK_TILES[sectionId];
      expect(tiles.length).toBeGreaterThan(0);
      const uniqueIds = new Set(tiles.map((t) => t.id));
      expect(uniqueIds.size).toBe(tiles.length);
    }
  });
});

describe('useSectionQuickPrefs', () => {
  beforeEach(() => {
    mocks.flagEnabled = true;
    mocks.store.clear();
  });

  it('toggles, reorders, hides, and resets tiles', () => {
    const prefs = useSectionQuickPrefs();

    expect(prefs.isSectionEnabled('tasks')).toBe(true);
    const initial = prefs.getVisibleTiles('tasks').map((t) => t.id);
    expect(initial.length).toBeGreaterThan(1);

    const second = initial[1] ?? '';
    prefs.moveTile('tasks', second, 'up');
    const reordered = prefs.getVisibleTiles('tasks').map((t) => t.id);
    expect(reordered[0]).toBe(second);
    expect(reordered[1]).toBe(initial[0]);

    prefs.toggleTile('tasks', second);
    expect(prefs.getVisibleTiles('tasks').map((t) => t.id)).not.toContain(
      second
    );

    prefs.setSectionEnabled('tasks', false);
    expect(prefs.isSectionEnabled('tasks')).toBe(false);

    prefs.resetSection('tasks');
    expect(prefs.isSectionEnabled('tasks')).toBe(true);
    expect(prefs.getVisibleTiles('tasks').map((t) => t.id)).toEqual(initial);

    prefs.setSectionEnabled('crm', false);
    prefs.resetAll();
    expect(prefs.isSectionEnabled('crm')).toBe(true);
  });

  it('drops saved tiles that no longer exist, so one move reorders', () => {
    mocks.store.set(SECTION_QUICK_PREFS_KEY, {
      version: 1,
      sections: {
        tasks: {
          enabled: true,
          tileIds: ['tasks-create', 'tasks-removed', 'tasks-board'],
        },
      },
    });
    const prefs = useSectionQuickPrefs();
    prefs.moveTile('tasks', 'tasks-create', 'down');
    expect(prefs.getSectionPrefs('tasks').tileIds).toEqual([
      'tasks-board',
      'tasks-create',
    ]);
  });
});

describe('SectionQuickBar', () => {
  beforeEach(() => {
    mocks.flagEnabled = true;
    mocks.store.clear();
  });

  afterEach(() => {
    cleanup();
  });

  it('runs the action of the clicked tile', () => {
    const newTask = vi.fn();
    const viewBoard = vi.fn();
    render(() => (
      <SectionQuickBar
        sectionId="tasks"
        actions={{ 'new-task': newTask, 'view-board': viewBoard }}
      />
    ));

    fireEvent.click(screen.getByText('Новая задача'));
    expect(newTask).toHaveBeenCalledTimes(1);
    expect(viewBoard).not.toHaveBeenCalled();
    fireEvent.click(screen.getByText('Доска статусов'));
    expect(viewBoard).toHaveBeenCalledTimes(1);
  });

  it('gives every Tasks tile a handler that does its own action', () => {
    const setState = vi.fn();
    const setTab = vi.fn();
    const { container } = render(() => (
      <SectionQuickBar
        sectionId="tasks"
        actions={taskQuickActions({ setState, setTab }, { board: true })}
      />
    ));

    // A tile whose action has no handler is hidden, so it would be missing.
    const shown = [...container.querySelectorAll('[data-quick-tile]')].map(
      (tile) => tile.getAttribute('data-quick-tile')
    );
    expect(shown).toEqual([
      'tasks-create',
      'tasks-my-today',
      'tasks-overdue',
      'tasks-board',
    ]);
    expect(shown).toEqual(SECTION_QUICK_TILES.tasks.map((tile) => tile.id));

    fireEvent.click(screen.getByText('Мои на сегодня'));
    expect(setTab).toHaveBeenCalledWith('my-tasks', {
      dueDate: { type: 'today' },
    });
    fireEvent.click(screen.getByText('Просроченные'));
    expect(setState).toHaveBeenLastCalledWith('dueDate', { type: 'overdue' });
    fireEvent.click(screen.getByText('Доска статусов'));
    expect(setState).toHaveBeenLastCalledWith('layout', 'board');
  });

  it('shows no tile that would do nothing', () => {
    render(() => <SectionQuickBar sectionId="tasks" />);
    expect(screen.getByText('Новая задача')).toBeTruthy();
    expect(screen.queryByText('Доска статусов')).toBeNull();

    const { container } = render(() => <SectionQuickBar sectionId="crm" />);
    expect(container.querySelector('[data-section-quick-bar]')).toBeNull();
  });

  it('renders nothing when feature flag is disabled', () => {
    mocks.flagEnabled = false;
    const { container } = render(() => <SectionQuickBar sectionId="tasks" />);
    expect(container.querySelector('[data-section-quick-bar]')).toBeNull();
  });

  it('allows toggling tiles and hiding the bar from the inline gear menu', () => {
    render(() => (
      <SectionQuickBar sectionId="tasks" actions={{ 'view-board': vi.fn() }} />
    ));

    fireEvent.click(
      screen.getByRole('button', { name: 'Настроить быстрые действия: Задачи' })
    );
    expect(screen.getByRole('dialog')).toBeTruthy();

    const checkbox = screen
      .getByRole('dialog')
      .querySelectorAll('input[type="checkbox"]')[0] as HTMLInputElement;
    fireEvent.click(checkbox);
    expect(screen.queryByRole('button', { name: /Новая задача/ })).toBeNull();

    fireEvent.click(screen.getByText('Скрыть панель в этом разделе'));
    expect(screen.queryByLabelText('Быстрые действия: Задачи')).toBeNull();
  });
});

describe('SectionQuickBarSettings', () => {
  beforeEach(() => {
    mocks.flagEnabled = true;
    mocks.store.clear();
  });

  afterEach(() => {
    cleanup();
  });

  it('lists every section and supports toggling and reordering', () => {
    const { container } = render(() => <SectionQuickBarSettings />);

    const rows = container.querySelectorAll('[data-quick-settings-section]');
    expect(rows.length).toBe(SECTION_QUICK_ORDER.length);

    const toggle = screen.getByLabelText(
      'Показать панель в разделе Задачи'
    ) as HTMLInputElement;
    expect(toggle.checked).toBe(true);
    fireEvent.click(toggle);
    expect(toggle.checked).toBe(false);

    const moveDown = screen.getByRole('button', {
      name: 'Опустить Новая задача',
    });
    fireEvent.click(moveDown);

    fireEvent.click(screen.getByRole('button', { name: 'Сбросить все' }));
    expect(toggle.checked).toBe(true);
  });
});
