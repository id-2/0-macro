import {
  formatTimeValue,
  parseTimeValue,
  timeValue,
} from '@app/components/date-time-range/time-options';
import type { CalendarTimeFormat } from '../types';

export const DEFAULT_WORKING_HOURS_START = '09:00';
export const DEFAULT_WORKING_HOURS_END = '18:00';
export const DEFAULT_WORKING_DAYS: readonly number[] = [1, 2, 3, 4, 5];

const HALF_HOUR_MINUTES = 30;
const MINUTES_PER_DAY = 24 * 60;

/** Validates a persisted `HH:mm` working-hours boundary. */
export function isValidWorkingTime(value: unknown): value is string {
  return (
    typeof value === 'string' &&
    /^\d{2}:\d{2}$/.test(value) &&
    parseTimeValue(value) !== undefined
  );
}

/** Normalizes persisted weekday indices (0-6) and falls back to Mon-Fri. */
export function normalizeWorkingDays(value: unknown): number[] {
  if (!Array.isArray(value)) return [...DEFAULT_WORKING_DAYS];
  const valid = [...new Set(value)].filter(
    (day): day is number => Number.isInteger(day) && day >= 0 && day <= 6
  );
  return valid.length > 0 ? valid : [...DEFAULT_WORKING_DAYS];
}

/** Half-hour time choices for working-hours start and end controls. */
export function workingHoursTimeOptions(
  format: CalendarTimeFormat
): Array<{ id: string; name: string }> {
  const options: Array<{ id: string; name: string }> = [];
  for (
    let minutes = 0;
    minutes < MINUTES_PER_DAY;
    minutes += HALF_HOUR_MINUTES
  ) {
    const id = timeValue(minutes);
    options.push({
      id,
      name: formatTimeValue(id, format) ?? id,
    });
  }
  return options;
}
