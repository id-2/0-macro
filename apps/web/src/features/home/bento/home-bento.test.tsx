import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HomeBentoView } from './HomeBentoView';
import {
  createDefaultHomeLayout,
  HOME_BENTO_PREFS_KEY,
  reorderWidgetList,
  useHomeLayout,
} from './use-home-layout';
import {
  ASK_ROX_MENTION_CHIPS,
  AskRoxWidget,
  DEFAULT_ASK_ROX_MODEL,
  DEFAULT_TOP_SESSIONS_LIMIT,
  RecentSessionsWidget,
} from './widgets/AskRoxAndSessionsRow';
import {
  buildAnnouncementIcs,
  TEAM_ANNOUNCEMENTS,
} from './widgets/LearningAndShortcutsRow';

beforeEach(() => {
  localStorage.clear();
});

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
      api.setActiveDockPanel('news');

      const savedRaw = localStorage.getItem(HOME_BENTO_PREFS_KEY);
      expect(savedRaw).not.toBeNull();
      const saved = JSON.parse(savedRaw as string);

      expect(saved.activeDockPanel).toBe('news');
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
});

describe('AskRoxWidget & RecentSessionsWidget', () => {
  it('defaults to Rox R1 Max, supports mode switching, mention chips, and submit', () => {
    const onSubmit = vi.fn();
    render(() => <AskRoxWidget onSubmit={onSubmit} />);

    const modelSelect = screen.getByLabelText(
      'Модель Rox'
    ) as HTMLSelectElement;
    expect(modelSelect.value).toBe(DEFAULT_ASK_ROX_MODEL);
    expect(DEFAULT_ASK_ROX_MODEL).toBe('Rox R1 Max');

    fireEvent.click(screen.getByRole('tab', { name: 'Агент' }));
    for (const chip of ASK_ROX_MENTION_CHIPS) {
      expect(screen.getByRole('button', { name: chip })).toBeTruthy();
    }

    fireEvent.click(screen.getByRole('button', { name: '@Диск' }));
    const textarea = screen.getByLabelText(
      'Запрос к Rox'
    ) as HTMLTextAreaElement;
    fireEvent.input(textarea, {
      target: { value: `${textarea.value}Подготовь сводку` },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));

    expect(onSubmit).toHaveBeenCalledWith({
      prompt: '@Диск Подготовь сводку',
      mode: 'Агент',
      model: 'Rox R1 Max',
    });
  });

  it('renders Top 7 recent sessions by default', () => {
    render(() => <RecentSessionsWidget />);
    expect(DEFAULT_TOP_SESSIONS_LIMIT).toBe(7);
    expect(screen.getByText('Последние сессии · Топ 7')).toBeTruthy();
    expect(screen.getAllByTestId('recent-session-row')).toHaveLength(7);
  });
});

describe('buildAnnouncementIcs', () => {
  it('generates a valid RFC 5545 calendar invite for team announcements', () => {
    const announcement = TEAM_ANNOUNCEMENTS[0]!;
    const ics = buildAnnouncementIcs(announcement);

    expect(ics).toContain('BEGIN:VCALENDAR');
    expect(ics).toContain('VERSION:2.0');
    expect(ics).toContain('BEGIN:VEVENT');
    expect(ics).toContain(`UID:${announcement.id}@rox.one`);
    expect(ics).toContain(`SUMMARY:${announcement.title}`);
    expect(ics).toContain(`LOCATION:${announcement.location}`);
    expect(ics).toContain('END:VEVENT');
    expect(ics).toContain('END:VCALENDAR');
  });
});

describe('HomeBentoView', () => {
  it('toggles news and activity dock panels with built-in fallbacks and custom slots', () => {
    const { unmount } = render(() => <HomeBentoView />);

    expect(screen.getByTestId('mac-status-strip')).toBeTruthy();
    expect(screen.queryByTestId('home-dock-panel-desktop')).toBeNull();

    const newsBtn = screen.getByRole('button', { name: 'Новостная лента' });
    fireEvent.click(newsBtn);
    expect(screen.getByTestId('home-dock-panel-desktop')).toBeTruthy();
    expect(screen.getAllByTestId('default-news-dock').length).toBeGreaterThan(
      0
    );

    const activityBtn = screen.getByRole('button', { name: 'Активити' });
    fireEvent.click(activityBtn);
    expect(
      screen.getAllByTestId('default-activity-dock').length
    ).toBeGreaterThan(0);

    fireEvent.click(activityBtn);
    expect(screen.queryByTestId('home-dock-panel-desktop')).toBeNull();

    unmount();

    render(() => (
      <HomeBentoView
        renderNewsDock={() => <div data-testid="custom-news-slot">News</div>}
      />
    ));
    fireEvent.click(screen.getByRole('button', { name: 'Новостная лента' }));
    expect(screen.getAllByTestId('custom-news-slot').length).toBeGreaterThan(0);
  });

  it('supports widget catalog toggle and span resize in customize mode', () => {
    render(() => <HomeBentoView />);

    expect(screen.queryByTestId('bento-slot-pinned-bases')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '+ Виджет' }));
    expect(screen.getByTestId('widget-catalog-drawer')).toBeTruthy();

    const checkbox = screen
      .getByText('Закреплённые базы')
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

  it('supports interactive shortcuts, video lesson modal, and operational widget open callbacks', () => {
    const onRunShortcut = vi.fn();
    const onOpenSection = vi.fn();
    render(() => (
      <HomeBentoView
        onRunShortcut={onRunShortcut}
        onOpenSection={onOpenSection}
      />
    ));

    fireEvent.click(screen.getByText('Палитра команд'));
    expect(onRunShortcut).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByText('Командная палитра и быстрый поиск'));
    expect(screen.getByTestId('video-lesson-modal')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
    expect(screen.queryByTestId('video-lesson-modal')).toBeNull();

    const openButtons = screen.getAllByRole('button', { name: 'Открыть →' });
    expect(openButtons.length).toBeGreaterThanOrEqual(4);
    fireEvent.click(openButtons[0]!);
    expect(onOpenSection).toHaveBeenCalledWith('documents');
  });
});
