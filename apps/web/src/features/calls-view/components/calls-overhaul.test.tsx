import { t } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CallsEmptyState } from './CallsEmptyState';
import {
  CALLS_QUICK_ACTIONS,
  CallsQuickActionsPanel,
} from './CallsQuickActionsPanel';
import {
  formatCountdownLabel,
  type UpcomingMeeting,
  UpcomingMeetingCard,
} from './UpcomingMeetingCard';

afterEach(cleanup);

const meeting: UpcomingMeeting = {
  id: 'mtg-1',
  title: 'Обзор спринта',
  when: '15:00 – 15:45',
  startsInMinutes: 15,
  attendeeCount: 5,
  joinable: true,
};

describe('CallsQuickActionsPanel', () => {
  it('reports each action when its tile is pressed', () => {
    const onAction = vi.fn();
    render(() => <CallsQuickActionsPanel onAction={onAction} />);

    for (const item of CALLS_QUICK_ACTIONS) {
      fireEvent.click(screen.getByText(t(item.label)));
      expect(onAction).toHaveBeenLastCalledWith(item.id);
    }
  });
});

describe('UpcomingMeetingCard', () => {
  const card = (next: UpcomingMeeting | null) => {
    const onJoin = vi.fn();
    const onOpenCalendar = vi.fn();
    render(() => (
      <UpcomingMeetingCard
        meeting={next}
        onJoin={onJoin}
        onOpenCalendar={onOpenCalendar}
      />
    ));
    return { onJoin, onOpenCalendar };
  };
  const joinButton = () =>
    screen.queryByRole('button', {
      name: t('callsView.joinNamed', { title: meeting.title }),
    });

  it('joins a meeting that has a call link', () => {
    const { onJoin } = card(meeting);
    fireEvent.click(joinButton()!);
    expect(onJoin).toHaveBeenCalledWith(meeting);
  });

  it('offers the calendar instead of a new call when there is no link', () => {
    const { onOpenCalendar } = card({ ...meeting, joinable: false });
    expect(joinButton()).toBeNull();
    fireEvent.click(
      screen.getByRole('button', { name: t('callsView.openCalendar') })
    );
    expect(onOpenCalendar).toHaveBeenCalledOnce();
  });

  it('shows no attendee count when the event has none', () => {
    card({ ...meeting, attendeeCount: undefined });
    expect(
      screen.queryByText(t('callsView.attendees', { count: 5 }))
    ).toBeNull();
  });
});

describe('formatCountdownLabel', () => {
  it('picks the unit by distance', () => {
    expect(formatCountdownLabel(undefined)).toBe(t('callsView.now'));
    expect(formatCountdownLabel(-5)).toBe(t('callsView.now'));
    expect(formatCountdownLabel(12)).toBe(
      t('callsView.inMinutes', { minutes: 12 })
    );
    expect(formatCountdownLabel(60)).toBe(t('callsView.inHours', { hours: 1 }));
    expect(formatCountdownLabel(95)).toBe(
      t('callsView.inHoursMinutes', { hours: 1, minutes: 35 })
    );
    expect(formatCountdownLabel(3 * 24 * 60)).toBe(
      t('callsView.inDays', { count: 3 })
    );
  });
});

describe('CallsEmptyState', () => {
  const empty = (
    options: Partial<Parameters<typeof CallsEmptyState>[0]> = {}
  ) => {
    const handlers = {
      onClearFilters: vi.fn(),
      onClearSearch: vi.fn(),
      onShowAll: vi.fn(),
    };
    render(() => (
      <CallsEmptyState
        tab="missed"
        query=""
        filtered={false}
        filterNames={[]}
        {...handlers}
        {...options}
      />
    ));
    return handlers;
  };
  const press = (name: string) =>
    fireEvent.click(screen.getByRole('button', { name }));

  it('says there are no missed calls and leads back to all calls', () => {
    const { onShowAll } = empty();
    expect(screen.getByText(t('callsView.emptyMissedTitle'))).toBeTruthy();
    expect(screen.queryByText(t('callsView.clearFilters'))).toBeNull();
    press(t('callsView.showAll'));
    expect(onShowAll).toHaveBeenCalledOnce();
  });

  it('blames the filters, and names them, when they hide missed calls', () => {
    const { onClearFilters } = empty({
      filtered: true,
      filterNames: [t('callsView.external')],
    });
    expect(
      screen.getByText(t('callsView.emptyFilteredMissedTitle'))
    ).toBeTruthy();
    expect(
      screen.getByText(
        t('callsView.emptyFilteredBy', { filters: t('callsView.external') })
      )
    ).toBeTruthy();
    press(t('callsView.clearFilters'));
    expect(onClearFilters).toHaveBeenCalledOnce();
  });

  it('offers to clear a search that found nothing', () => {
    const { onClearSearch } = empty({ query: 'abc' });
    press(t('callsView.clearSearch'));
    expect(onClearSearch).toHaveBeenCalledOnce();
  });
});
