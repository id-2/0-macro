import { describe, expect, it } from 'vitest';
import {
  type BriefState,
  isBriefDue,
  minutesOfTime,
  shownSources,
  timeOfMinutes,
  withSource,
} from './schedule';

const settings = { enabled: true, showAt: 9 * 60, hiddenSources: [] };
const state = (change: Partial<BriefState> = {}): BriefState => ({
  settings,
  ...change,
});

describe('isBriefDue', () => {
  const at = (hour: number, minute = 0) => new Date(2026, 11, 28, hour, minute);

  it('waits for the time the person set, by their own clock', () => {
    expect(isBriefDue(state(), at(8, 59))).toBe(false);
    expect(isBriefDue(state(), at(9))).toBe(true);
    expect(isBriefDue(state(), at(23))).toBe(true);
  });

  it('comes once a day', () => {
    expect(isBriefDue(state({ lastShownOn: '2026-12-28' }), at(10))).toBe(
      false
    );
    expect(isBriefDue(state({ lastShownOn: '2026-12-27' }), at(10))).toBe(true);
    // Shown further east, where the next day had begun.
    expect(isBriefDue(state({ lastShownOn: '2026-12-29' }), at(10))).toBe(
      false
    );
  });

  it('never comes when switched off', () => {
    const off = state({ settings: { ...settings, enabled: false } });
    expect(isBriefDue(off, at(10))).toBe(false);
  });
});

it('leaves out hidden sources and keeps ids it does not know', () => {
  const chosen = { ...settings, hiddenSources: ['mail', 'from-the-future'] };
  expect(shownSources(chosen)).not.toContain('mail');
  expect(withSource(chosen, 'mail', true).hiddenSources).toEqual([
    'from-the-future',
  ]);
  expect(withSource(chosen, 'mail', false).hiddenSources).toEqual([
    'from-the-future',
    'mail',
  ]);
});

it('reads and writes the value of a time field', () => {
  expect(timeOfMinutes(545)).toBe('09:05');
  expect(minutesOfTime('09:05')).toBe(545);
  expect(minutesOfTime('23:59:00')).toBe(1439);
  expect(minutesOfTime('')).toBeUndefined();
  expect(minutesOfTime('24:00')).toBeUndefined();
});
