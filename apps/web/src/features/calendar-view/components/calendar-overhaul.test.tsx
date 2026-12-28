/**
 * @vitest-environment jsdom
 */

import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CalendarModePanel, CalendarModeTabs } from './CalendarModeTabs';
import {
  CURRENT_TIME_UPDATE_INTERVAL_MS,
  CurrentTimeLine,
  formatCurrentTime,
  getCurrentTimePercent,
} from './CurrentTimeLine';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('CurrentTimeLine', () => {
  it('formats time as zero-padded HH:MM and computes day percentage', () => {
    const morning = new Date(2026, 9, 20, 9, 5);
    expect(formatCurrentTime(morning)).toBe('09:05');
    expect(getCurrentTimePercent(morning)).toBeCloseTo((545 / 1440) * 100, 4);

    const midnight = new Date(2026, 9, 20, 0, 0);
    expect(formatCurrentTime(midnight)).toBe('00:00');
    expect(getCurrentTimePercent(midnight)).toBe(0);
  });

  it('renders a red horizontal line with an HH:MM pill positioned at current time', () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 9, 20, 14, 30));

    render(() => <CurrentTimeLine />);

    const line = screen.getByTestId('current-time-line');
    const pill = screen.getByTestId('current-time-pill');
    expect(pill.textContent).toBe('14:30');
    expect(line.style.top).toBe(`${((14 * 60 + 30) / 1440) * 100}%`);
  });

  it('updates every 60 seconds and clears interval on cleanup', () => {
    vi.useFakeTimers();
    const clearIntervalSpy = vi.spyOn(window, 'clearInterval');
    vi.setSystemTime(new Date(2026, 9, 20, 10, 0));

    const { unmount } = render(() => <CurrentTimeLine />);
    expect(screen.getByTestId('current-time-pill').textContent).toBe('10:00');

    vi.advanceTimersByTime(CURRENT_TIME_UPDATE_INTERVAL_MS);
    expect(screen.getByTestId('current-time-pill').textContent).toBe('10:01');

    unmount();
    expect(clearIntervalSpy).toHaveBeenCalledTimes(1);
  });
});

describe('CalendarModeTabs', () => {
  it('renders Russian mode tabs and switches active mode', () => {
    const onChange = vi.fn();
    render(() => (
      <CalendarModeTabs activeMode="calendar" onChange={onChange} />
    ));

    const calendarTab = screen.getByRole('tab', { name: 'Календарь' });
    const roomsTab = screen.getByRole('tab', { name: 'Переговорки' });
    const slotsTab = screen.getByRole('tab', { name: 'Слоты записи' });

    expect(calendarTab.getAttribute('aria-selected')).toBe('true');
    expect(roomsTab.getAttribute('aria-selected')).toBe('false');
    expect(slotsTab.getAttribute('aria-selected')).toBe('false');

    fireEvent.click(roomsTab);
    expect(onChange).toHaveBeenCalledWith('rooms');

    fireEvent.click(slotsTab);
    expect(onChange).toHaveBeenCalledWith('slots');
  });

  it('is one tab stop moved by arrow, Home and End keys', () => {
    const onChange = vi.fn();
    render(() => (
      <CalendarModeTabs activeMode="calendar" onChange={onChange} />
    ));
    const calendarTab = screen.getByRole('tab', { name: 'Календарь' });
    const roomsTab = screen.getByRole('tab', { name: 'Переговорки' });
    const slotsTab = screen.getByRole('tab', { name: 'Слоты записи' });
    expect(
      [calendarTab, roomsTab, slotsTab].map((tab) => tab.tabIndex)
    ).toEqual([0, -1, -1]);

    fireEvent.keyDown(calendarTab, { key: 'ArrowRight' });
    expect(onChange).toHaveBeenLastCalledWith('rooms');
    expect(document.activeElement).toBe(roomsTab);

    fireEvent.keyDown(calendarTab, { key: 'ArrowLeft' });
    expect(onChange).toHaveBeenLastCalledWith('slots');
    expect(document.activeElement).toBe(slotsTab);

    fireEvent.keyDown(slotsTab, { key: 'Home' });
    expect(onChange).toHaveBeenLastCalledWith('calendar');
  });
});

describe('CalendarModePanel', () => {
  it('renders rooms empty state and returns to calendar', () => {
    const onBack = vi.fn();
    render(() => <CalendarModePanel mode="rooms" onBackToCalendar={onBack} />);

    expect(screen.getByTestId('calendar-mode-panel-rooms')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Переговорки' })).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Открыть настройки календаря' })
    ).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Скопировать запрос администратору' })
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole('button', { name: 'Вернуться к календарю' })
    );
    expect(onBack).toHaveBeenCalledOnce();
  });

  it('renders booking slots panel with scheduling actions', () => {
    const onBack = vi.fn();
    render(() => <CalendarModePanel mode="slots" onBackToCalendar={onBack} />);

    expect(screen.getByTestId('calendar-mode-panel-slots')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Слоты записи' })).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Открыть расписание и ссылки' })
    ).toBeTruthy();
  });
});
