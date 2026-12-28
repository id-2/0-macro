import { format } from 'date-fns';
import { BRIEF_SOURCE_IDS, type BriefSourceId } from './brief';

/** What a person chose for their brief, as the server keeps it. */
export type BriefSettings = {
  /** Whether it opens by itself once a day. */
  enabled: boolean;
  /** The earliest time it opens, in minutes after the person's midnight. */
  showAt: number;
  /** Ids of the sources left out; ones this version doesn't know are kept. */
  hiddenSources: readonly string[];
};

export type BriefState = {
  settings: BriefSettings;
  /** The last day it opened by itself, as `YYYY-MM-DD`. */
  lastShownOn?: string | null;
};

/** The day where the person is, as `YYYY-MM-DD`. */
export const briefDay = (now: Date): string => format(now, 'yyyy-MM-dd');

/** Whether the brief should open by itself now: its time came, today, first. */
export function isBriefDue(state: BriefState, now: Date): boolean {
  const { enabled, showAt } = state.settings;
  if (!enabled) return false;
  if (now.getHours() * 60 + now.getMinutes() < showAt) return false;
  return !state.lastShownOn || state.lastShownOn < briefDay(now);
}

export const shownSources = (settings: BriefSettings): BriefSourceId[] =>
  BRIEF_SOURCE_IDS.filter((id) => !settings.hiddenSources.includes(id));

export const withSource = (
  settings: BriefSettings,
  source: BriefSourceId,
  shown: boolean
): BriefSettings => {
  const others = settings.hiddenSources.filter((id) => id !== source);
  return { ...settings, hiddenSources: shown ? others : [...others, source] };
};

const pad = (value: number) => String(value).padStart(2, '0');

/** `540` as `09:00`, the value of a time field. */
export const timeOfMinutes = (minutes: number): string =>
  `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;

/** `09:00` as `540`; undefined while the field is not a whole time. */
export function minutesOfTime(time: string): number | undefined {
  const match = /^([01]\d|2[0-3]):([0-5]\d)/.exec(time);
  return match ? Number(match[1]) * 60 + Number(match[2]) : undefined;
}
