import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HomeBentoView, type HomeBentoViewProps } from './HomeBentoView';
import {
  createDefaultHomeLayout,
  HOME_BENTO_PREFS_KEY,
  normalizeHomeLayout,
  reorderWidgetList,
  useHomeLayout,
} from './use-home-layout';
import {
  AskRoxWidget,
  RECENT_SESSIONS_LIMIT,
  RecentSessionsWidget,
} from './widgets/AskRoxAndSessionsRow';

beforeEach(() => {
  localStorage.clear();
});

/** Home before anything has been created in the workspace. */
function emptyHome(
  overrides: Partial<HomeBentoViewProps> = {}
): HomeBentoViewProps {
  return {
    renderActivityDock: () => <div data-testid="activity-slot">Activity</div>,
    statusMetrics: { workingAgents: 0, syncLabel: 'Синхронизировано' },
    recentSessions: [],
    driveItems: [],
    chatItems: [],
    taskItems: [],
    agentsMailItems: [],
    pinnedBaseItems: [],
    crmItems: [],
    calendarItems: [],
    onAskRoxSubmit: vi.fn(),
    ...overrides,
  };
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.clearAllMocks();
});

describe('useHomeLayout', () => {
  it('persists span resize, toggle, reorder, and dock panel changes to localStorage', () => {
    createRoot((dispose) => {
      const api = useHomeLayout();

      api.setWidgetSpan('ask-rox', 'full');
      api.toggleWidget('pinned-bases', true);
      api.reorderWidgets('recent-sessions', 'ask-rox');
      api.setActiveDockPanel('activity');

      const savedRaw = localStorage.getItem(HOME_BENTO_PREFS_KEY);
      expect(savedRaw).not.toBeNull();
      const saved = JSON.parse(savedRaw as string);

      expect(saved.activeDockPanel).toBe('activity');
      const askRox = saved.widgets.find(
        (w: { id: string }) => w.id === 'ask-rox'
      );
      const pinnedBases = saved.widgets.find(
        (w: { id: string }) => w.id === 'pinned-bases'
      );
      const recent = saved.widgets.find(
        (w: { id: string }) => w.id === 'recent-sessions'
      );

      expect(askRox.span).toBe('full');
      expect(pinnedBases.enabled).toBe(true);
      expect(recent.order).toBeLessThan(askRox.order);

      dispose();
    });
  });

  it('reorders widgets cleanly without dropping any entries', () => {
    const defaults = createDefaultHomeLayout().widgets;
    const reordered = reorderWidgetList(defaults, 'my-tasks', 'ask-rox');
    expect(reordered).toHaveLength(defaults.length);
    const myTasks = reordered.find((w) => w.id === 'my-tasks');
    const askRox = reordered.find((w) => w.id === 'ask-rox');
    expect(myTasks!.order).toBeLessThan(askRox!.order);
  });

  it('drops a saved widget or side panel that no longer exists', () => {
    const saved = JSON.parse(
      '{"version":1,"activeDockPanel":"news","widgets":[{"id":"passwords-quick","enabled":true,"order":0,"span":"1/3"}]}'
    );
    const layout = normalizeHomeLayout(saved);
    expect(layout.widgets.map((w) => w.id)).toEqual(
      createDefaultHomeLayout().widgets.map((w) => w.id)
    );
    expect(layout.activeDockPanel).toBe('none');
  });
});

describe('AskRoxWidget & RecentSessionsWidget', () => {
  it('submits the trimmed prompt and offers no choice it would ignore', () => {
    const onSubmit = vi.fn();
    render(() => <AskRoxWidget onSubmit={onSubmit} />);

    expect(screen.queryByRole('combobox')).toBeNull();
    expect(screen.queryByRole('tab')).toBeNull();
    fireEvent.input(screen.getByLabelText('Запрос к Rox'), {
      target: { value: ' Подготовь сводку ' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));

    expect(onSubmit).toHaveBeenCalledWith('Подготовь сводку');
  });

  it('lists the newest sessions up to the limit', () => {
    const sessions = Array.from({ length: 9 }, (_, index) => ({
      id: `session-${index}`,
      name: `Сессия ${index}`,
    }));
    render(() => (
      <RecentSessionsWidget sessions={sessions} emptyLabel="Нет сессий" />
    ));
    expect(screen.getAllByTestId('recent-session-row')).toHaveLength(
      RECENT_SESSIONS_LIMIT
    );
  });
});

describe('HomeBentoView', () => {
  it('shows an empty workspace as empty', () => {
    render(() => <HomeBentoView {...emptyHome()} />);

    expect(screen.getByTestId('mac-status-strip').textContent).toBe(
      'Недавних агентов в работе: 0Синхронизировано'
    );
    expect(screen.queryAllByTestId('recent-session-row')).toHaveLength(0);
    for (const label of [
      'Нет сессий',
      'Нет документов',
      'Нет чатов',
      'Нет задач',
      'Нет сессий и писем',
    ]) {
      expect(screen.getByText(label)).toBeTruthy();
    }
  });

  it('does not call a list empty before it has loaded', () => {
    render(() => (
      <HomeBentoView
        {...emptyHome({
          pendingLabel: 'Загрузка…',
          statusMetrics: { syncLabel: 'Обновление…' },
        })}
      />
    ));
    expect(screen.getByTestId('mac-status-strip').textContent).toBe(
      'Обновление…'
    );
    expect(screen.getAllByText('Загрузка…')).toHaveLength(5);
    expect(screen.queryByText('Нет документов')).toBeNull();
  });

  it('toggles the activity dock panel', () => {
    render(() => <HomeBentoView {...emptyHome()} />);
    expect(screen.queryByTestId('home-dock-panel-desktop')).toBeNull();

    const activityBtn = screen.getByRole('button', { name: 'Активити' });
    fireEvent.click(activityBtn);
    expect(screen.getAllByTestId('activity-slot').length).toBeGreaterThan(0);

    fireEvent.click(activityBtn);
    expect(screen.queryByTestId('home-dock-panel-desktop')).toBeNull();
  });

  it('supports widget catalog toggle and span resize in customize mode', () => {
    render(() => <HomeBentoView {...emptyHome()} />);

    expect(screen.queryByTestId('bento-slot-pinned-bases')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '+ Виджет' }));
    expect(screen.getByTestId('widget-catalog-drawer')).toBeTruthy();

    const checkbox = screen
      .getByText('Базы · недавние')
      .closest('label')!
      .querySelector('input[type="checkbox"]') as HTMLInputElement;
    fireEvent.click(checkbox);
    expect(screen.getByTestId('bento-slot-pinned-bases')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Настроить' }));
    const slot = screen.getByTestId('bento-slot-pinned-bases');
    expect(slot.getAttribute('data-span')).toBe('1/3');

    const fullButton = Array.from(slot.querySelectorAll('button')).find(
      (btn) => btn.textContent?.trim() === 'Полная'
    ) as HTMLButtonElement;
    fireEvent.click(fullButton);
    expect(
      screen.getByTestId('bento-slot-pinned-bases').getAttribute('data-span')
    ).toBe('full');
  });

  it('opens the section behind a widget', () => {
    const onOpenSection = vi.fn();
    render(() => <HomeBentoView {...emptyHome({ onOpenSection })} />);

    const openButtons = screen.getAllByRole('button', { name: 'Открыть →' });
    expect(openButtons).toHaveLength(4);
    fireEvent.click(openButtons[0]!);
    expect(onOpenSection).toHaveBeenCalledWith('documents');
  });

  it('offers three different lessons', () => {
    render(() => <HomeBentoView {...emptyHome()} />);

    const posters = Array.from(
      screen.getByTestId('video-lessons-widget').querySelectorAll('img'),
      (poster) => poster.getAttribute('src')
    );
    expect(posters).toHaveLength(3);
    expect(new Set(posters).size).toBe(3);
  });
});
