import { SectionQuickBarSettings } from '@app/features/settings/components/section-quick-bar-settings';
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
import { useSectionQuickPrefs } from './use-section-quick-prefs';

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
  it('defines all 16 sections with at least 4 unique tiles each', () => {
    expect(SECTION_QUICK_ORDER).toHaveLength(16);
    for (const sectionId of SECTION_QUICK_ORDER) {
      expect(SECTION_QUICK_META[sectionId].label.length).toBeGreaterThan(0);
      const tiles = SECTION_QUICK_TILES[sectionId];
      expect(tiles.length).toBeGreaterThanOrEqual(4);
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
    expect(initial).toHaveLength(4);

    const second = initial[1] ?? '';
    const third = initial[2] ?? '';
    prefs.moveTile('tasks', second, 'up');
    const reordered = prefs.getVisibleTiles('tasks').map((t) => t.id);
    expect(reordered[0]).toBe(second);
    expect(reordered[1]).toBe(initial[0]);

    prefs.toggleTile('tasks', third);
    expect(prefs.getVisibleTiles('tasks').map((t) => t.id)).not.toContain(
      third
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
});

describe('SectionQuickBar', () => {
  beforeEach(() => {
    mocks.flagEnabled = true;
    mocks.store.clear();
  });

  afterEach(() => {
    cleanup();
  });

  it('renders tiles and invokes onAction when clicked', () => {
    const onAction = vi.fn();
    render(() => <SectionQuickBar sectionId="tasks" onAction={onAction} />);

    const bar = screen.getByLabelText('Быстрые действия: Задачи');
    expect(bar).toBeTruthy();

    fireEvent.click(screen.getByText('Новая задача'));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'tasks-create' })
    );
  });

  it('renders nothing when feature flag is disabled', () => {
    mocks.flagEnabled = false;
    const { container } = render(() => <SectionQuickBar sectionId="tasks" />);
    expect(container.querySelector('[data-section-quick-bar]')).toBeNull();
  });

  it('allows toggling tiles and hiding the bar from the inline gear menu', () => {
    render(() => <SectionQuickBar sectionId="mail" />);

    fireEvent.click(
      screen.getByRole('button', { name: 'Настроить быстрые действия: Почта' })
    );
    expect(screen.getByRole('dialog')).toBeTruthy();

    const checkbox = screen
      .getByRole('dialog')
      .querySelectorAll('input[type="checkbox"]')[0] as HTMLInputElement;
    fireEvent.click(checkbox);
    expect(
      screen.queryByRole('button', { name: /Написать письмо/ })
    ).toBeNull();

    fireEvent.click(screen.getByText('Скрыть панель в этом разделе'));
    expect(screen.queryByLabelText('Быстрые действия: Почта')).toBeNull();
  });

  it('safely dispatches default actions when onAction is omitted', () => {
    render(() => <SectionQuickBar sectionId="tasks" />);
    expect(() =>
      fireEvent.click(screen.getByText('Новая задача'))
    ).not.toThrow();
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

  it('lists all 16 sections and supports toggling and reordering', () => {
    const { container } = render(() => <SectionQuickBarSettings />);

    const rows = container.querySelectorAll('[data-quick-settings-section]');
    expect(rows.length).toBe(16);

    const toggle = screen.getByLabelText(
      'Показать панель в разделе Главная'
    ) as HTMLInputElement;
    expect(toggle.checked).toBe(true);
    fireEvent.click(toggle);
    expect(toggle.checked).toBe(false);

    const moveDown = screen.getByRole('button', {
      name: 'Опустить Спросить Rox',
    });
    fireEvent.click(moveDown);

    fireEvent.click(screen.getByRole('button', { name: 'Сбросить все' }));
    expect(toggle.checked).toBe(true);
  });
});
