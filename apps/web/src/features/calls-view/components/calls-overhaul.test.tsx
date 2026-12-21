import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  CALLS_QUICK_ACTIONS,
  type CallsQuickActionId,
  CallsQuickActionsPanel,
} from './CallsQuickActionsPanel';
import {
  formatCountdownLabel,
  type UpcomingMeeting,
  UpcomingMeetingCard,
} from './UpcomingMeetingCard';

const sampleMeeting: UpcomingMeeting = {
  id: 'mtg-1',
  title: 'Обзор спринта',
  timeRange: '15:00 – 15:45',
  startsInMinutes: 15,
  attendeeCount: 5,
  attendeePreview: 'Анна, Денис и ещё 3',
  aiNotesEnabled: true,
  channelName: '#product',
};

describe('CallsQuickActionsPanel', () => {
  afterEach(() => {
    cleanup();
  });

  it('renders all 6 quick action tiles in a responsive 2-column grid', () => {
    render(() => <CallsQuickActionsPanel />);

    expect(CALLS_QUICK_ACTIONS).toHaveLength(6);
    const expectedLabels = [
      'Новая встреча',
      'Войти по коду',
      'Запланировать',
      'Показать экран',
      'AI-конспекты',
      'Телефония',
    ];
    for (const label of expectedLabels) {
      expect(screen.getByText(label)).toBeTruthy();
    }

    const panel = screen.getByLabelText('Быстрые действия звонков');
    const grid = panel.querySelector('.grid');
    expect(grid?.className).toContain('grid-cols-2');
  });

  it('invokes onAction with the corresponding action id when clicked', () => {
    const onAction = vi.fn<(id: CallsQuickActionId) => void>();
    render(() => <CallsQuickActionsPanel onAction={onAction} />);

    for (const item of CALLS_QUICK_ACTIONS) {
      fireEvent.click(screen.getByText(item.label));
      expect(onAction).toHaveBeenLastCalledWith(item.id);
    }
    expect(onAction).toHaveBeenCalledTimes(6);
  });
});

describe('UpcomingMeetingCard', () => {
  afterEach(() => {
    cleanup();
  });

  it('renders countdown, metadata, AI-notes status, and fires onJoin', () => {
    const onJoin = vi.fn<(meeting: UpcomingMeeting) => void>();
    const onViewDetails = vi.fn<(meeting: UpcomingMeeting) => void>();

    render(() => (
      <UpcomingMeetingCard
        meeting={sampleMeeting}
        onJoin={onJoin}
        onViewDetails={onViewDetails}
      />
    ));

    expect(screen.getByText('Обзор спринта')).toBeTruthy();
    expect(screen.getByText('Через 15 мин')).toBeTruthy();
    expect(screen.getByText('15:00 – 15:45')).toBeTruthy();
    expect(screen.getByText(/5 участников/)).toBeTruthy();
    expect(screen.getByText('AI-конспект включён')).toBeTruthy();
    expect(screen.getByText('#product')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Войти' }));
    expect(onJoin).toHaveBeenCalledWith(sampleMeeting);

    fireEvent.click(screen.getByRole('button', { name: 'Подробнее' }));
    expect(onViewDetails).toHaveBeenCalledWith(sampleMeeting);
  });

  it('renders disabled AI-notes badge when aiNotesEnabled is false', () => {
    render(() => (
      <UpcomingMeetingCard
        meeting={{
          ...sampleMeeting,
          aiNotesEnabled: false,
          startsInMinutes: 0,
        }}
      />
    ));

    expect(screen.getByText('Сейчас')).toBeTruthy();
    expect(screen.getByText('AI-конспект выключен')).toBeTruthy();
  });

  it('renders empty state when no meeting is provided', () => {
    render(() => <UpcomingMeetingCard meeting={null} />);
    expect(screen.getByText('Ближайших встреч пока нет')).toBeTruthy();
  });

  it('hides empty state when showEmptyState is false', () => {
    const { container } = render(() => (
      <UpcomingMeetingCard meeting={null} showEmptyState={false} />
    ));
    expect(container.innerHTML).toBe('');
  });
});

describe('formatCountdownLabel', () => {
  it('formats current, minute, and hour countdowns', () => {
    expect(formatCountdownLabel(undefined)).toBe('Сейчас');
    expect(formatCountdownLabel(0)).toBe('Сейчас');
    expect(formatCountdownLabel(-5)).toBe('Сейчас');
    expect(formatCountdownLabel(12)).toBe('Через 12 мин');
    expect(formatCountdownLabel(60)).toBe('Через 1 ч');
    expect(formatCountdownLabel(95)).toBe('Через 1 ч 35 мин');
  });
});
