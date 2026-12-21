import { createSharedRoot } from '@solid-primitives/rootless';
import { makePersisted } from '@solid-primitives/storage';
import type { Accessor } from 'solid-js';
import { createStore } from 'solid-js/store';
import {
  CALENDAR_PREFERENCES_KEY,
  getPreferredCalendarPeriodView,
} from '../calendar-preferences';
import type { EventEditorConferenceChoice } from '../components/composer/event-form-model';
import type { CalendarCallChoice } from '../core/calendar-call';
import type {
  CalendarPeriodView,
  CalendarTimeFormat,
  CalendarWeekStart,
} from '../types';
import { getDefaultCalendarTimeFormat } from './time-format';
import {
  DEFAULT_WORKING_DAYS,
  DEFAULT_WORKING_HOURS_END,
  DEFAULT_WORKING_HOURS_START,
  isValidWorkingTime,
  normalizeWorkingDays,
} from './working-hours';

interface CalendarPreferences {
  periodView: CalendarPeriodView;
  hiddenSourceIds: string[];
  teamOooMemberSelections: Record<string, string[] | undefined>;
  sourceColors: Record<string, string | undefined>;
  accountColors: Record<string, string | undefined>;
  showWeekends: boolean;
  highlightWeekends: boolean;
  showWorkingHours: boolean;
  workingHoursStart: string;
  workingHoursEnd: string;
  workingDays: number[];
  weekStartsOn: CalendarWeekStart;
  timeFormat: CalendarTimeFormat;
  showNextMeetingBadge: boolean;
  conferenceChoicesByAccount: Record<
    string,
    Record<string, CalendarCallChoice | undefined> | undefined
  >;
}

/** One persisted store, so preference changes reach invitation cards outside the calendar. */
export const useCalendarPreferences = createSharedRoot(() => {
  const defaultPreferences: CalendarPreferences = {
    periodView: getPreferredCalendarPeriodView(),
    hiddenSourceIds: [],
    teamOooMemberSelections: {},
    sourceColors: {},
    accountColors: {},
    showWeekends: true,
    highlightWeekends: true,
    showWorkingHours: true,
    workingHoursStart: DEFAULT_WORKING_HOURS_START,
    workingHoursEnd: DEFAULT_WORKING_HOURS_END,
    workingDays: [...DEFAULT_WORKING_DAYS],
    weekStartsOn: 1,
    timeFormat: getDefaultCalendarTimeFormat(),
    showNextMeetingBadge: true,
    conferenceChoicesByAccount: {},
  };
  const [preferences, setPreferences] = makePersisted(
    createStore<CalendarPreferences>(defaultPreferences),
    {
      name: CALENDAR_PREFERENCES_KEY,
      deserialize: (value) => {
        const parsed = JSON.parse(value) as Partial<CalendarPreferences>;
        return {
          ...defaultPreferences,
          ...parsed,
          highlightWeekends:
            typeof parsed.highlightWeekends === 'boolean'
              ? parsed.highlightWeekends
              : defaultPreferences.highlightWeekends,
          showWorkingHours:
            typeof parsed.showWorkingHours === 'boolean'
              ? parsed.showWorkingHours
              : defaultPreferences.showWorkingHours,
          workingHoursStart: isValidWorkingTime(parsed.workingHoursStart)
            ? parsed.workingHoursStart
            : defaultPreferences.workingHoursStart,
          workingHoursEnd: isValidWorkingTime(parsed.workingHoursEnd)
            ? parsed.workingHoursEnd
            : defaultPreferences.workingHoursEnd,
          workingDays: normalizeWorkingDays(parsed.workingDays),
        };
      },
    }
  );
  return [preferences, setPreferences] as const;
});

/** Remember choices per connected account and user, never across account boundaries. */
export function useCalendarConferencePreference(
  userId: Accessor<string | undefined>
) {
  const [preferences, setPreferences] = useCalendarPreferences();
  return {
    value: (accountId: string | undefined): CalendarCallChoice | undefined => {
      const id = userId();
      const value =
        id && accountId
          ? preferences.conferenceChoicesByAccount[id]?.[accountId]
          : undefined;
      return value === 'macro' ||
        value === 'google_meet' ||
        value === 'microsoft_teams' ||
        value === 'none'
        ? value
        : undefined;
    },
    remember: (
      accountId: string | undefined,
      value: EventEditorConferenceChoice
    ) => {
      const id = userId();
      if (!id || !accountId) return;
      setPreferences('conferenceChoicesByAccount', id, (choices) => ({
        ...choices,
        [accountId]: value,
      }));
    },
  };
}
