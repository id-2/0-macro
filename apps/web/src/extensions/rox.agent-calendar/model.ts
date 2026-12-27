// Activity calendar and timesheet aggregation helpers for `rox.agent-calendar`.

import type { Host } from '@rox-one/extension-sdk';

export interface ActivityEntry {
  readonly sessionId: string;
  readonly projectId: string;
  readonly projectName: string;
  readonly day: string;
  readonly minutes: number;
}

export interface ProjectAggregate {
  readonly projectId: string;
  readonly projectName: string;
  readonly sessions: number;
  readonly minutes: number;
  readonly hours: number;
}

export interface DayAggregate {
  readonly day: string;
  readonly sessions: number;
  readonly minutes: number;
  readonly hours: number;
}

export interface TimesheetSummary {
  readonly totalSessions: number;
  readonly totalMinutes: number;
  readonly totalHours: number;
  readonly byProject: readonly ProjectAggregate[];
  readonly byDay: readonly DayAggregate[];
}

export interface SimpleChartData {
  readonly mark: 'bar';
  readonly title: string;
  readonly scale: 'category';
  readonly stack: boolean;
  readonly categories: readonly string[];
  readonly series: readonly string[];
  readonly points: readonly {
    readonly x: string;
    readonly label: string;
    readonly series: string;
    readonly value: number | null;
    readonly tip: string;
  }[];
  readonly omitted: number;
  readonly config: {
    readonly x: string;
    readonly y: readonly string[];
  };
}

export function roundHours(minutes: number): number {
  if (!Number.isFinite(minutes) || minutes <= 0) return 0;
  return Math.round((minutes / 60) * 100) / 100;
}

export function aggregateTimesheet(
  entries: readonly ActivityEntry[],
  projectFilter?: string
): TimesheetSummary {
  const cleanFilter = projectFilter?.trim();
  const filtered = entries.filter((entry) => {
    if (!Number.isFinite(entry.minutes) || entry.minutes < 0) return false;
    if (
      cleanFilter &&
      cleanFilter !== 'all' &&
      entry.projectId !== cleanFilter
    ) {
      return false;
    }
    return true;
  });

  if (filtered.length === 0) {
    return {
      totalSessions: 0,
      totalMinutes: 0,
      totalHours: 0,
      byProject: [],
      byDay: [],
    };
  }

  const projectMap = new Map<
    string,
    { projectName: string; sessions: Set<string>; minutes: number }
  >();
  const dayMap = new Map<string, { sessions: Set<string>; minutes: number }>();
  const allSessions = new Set<string>();
  let totalMinutes = 0;

  for (const entry of filtered) {
    totalMinutes += entry.minutes;
    allSessions.add(entry.sessionId);

    const existingProject = projectMap.get(entry.projectId);
    if (existingProject) {
      existingProject.sessions.add(entry.sessionId);
      existingProject.minutes += entry.minutes;
    } else {
      projectMap.set(entry.projectId, {
        projectName: entry.projectName || entry.projectId,
        sessions: new Set([entry.sessionId]),
        minutes: entry.minutes,
      });
    }

    const existingDay = dayMap.get(entry.day);
    if (existingDay) {
      existingDay.sessions.add(entry.sessionId);
      existingDay.minutes += entry.minutes;
    } else {
      dayMap.set(entry.day, {
        sessions: new Set([entry.sessionId]),
        minutes: entry.minutes,
      });
    }
  }

  const byProject: ProjectAggregate[] = Array.from(projectMap.entries())
    .map(([projectId, agg]) => ({
      projectId,
      projectName: agg.projectName,
      sessions: agg.sessions.size,
      minutes: agg.minutes,
      hours: roundHours(agg.minutes),
    }))
    .sort((a, b) => b.minutes - a.minutes);

  const byDay: DayAggregate[] = Array.from(dayMap.entries())
    .map(([day, agg]) => ({
      day,
      sessions: agg.sessions.size,
      minutes: agg.minutes,
      hours: roundHours(agg.minutes),
    }))
    .sort((a, b) => a.day.localeCompare(b.day));

  return {
    totalSessions: allSessions.size,
    totalMinutes,
    totalHours: roundHours(totalMinutes),
    byProject,
    byDay,
  };
}

export function buildProjectChartData(
  summary: TimesheetSummary,
  title: string,
  seriesLabel: string
): SimpleChartData {
  const categories = summary.byProject.map((row) => row.projectName);
  const points = summary.byProject.map((row) => ({
    x: row.projectName,
    label: row.projectName,
    series: seriesLabel,
    value: row.hours,
    tip: `${row.projectName}: ${row.hours}h (${row.sessions})`,
  }));
  return {
    mark: 'bar',
    title,
    scale: 'category',
    stack: false,
    categories,
    series: [seriesLabel],
    points,
    omitted: 0,
    config: { x: 'project', y: ['hours'] },
  };
}

export function buildDayChartData(
  summary: TimesheetSummary,
  title: string,
  seriesLabel: string
): SimpleChartData {
  const categories = summary.byDay.map((row) => row.day);
  const points = summary.byDay.map((row) => ({
    x: row.day,
    label: row.day,
    series: seriesLabel,
    value: row.hours,
    tip: `${row.day}: ${row.hours}h (${row.sessions})`,
  }));
  return {
    mark: 'bar',
    title,
    scale: 'category',
    stack: false,
    categories,
    series: [seriesLabel],
    points,
    omitted: 0,
    config: { x: 'day', y: ['hours'] },
  };
}

export async function loadActivityFromHost(
  host: Host
): Promise<ActivityEntry[]> {
  if (!host.permissions.has('sessions.read')) return [];
  const listFn = host.data?.sessions?.list;
  if (!listFn) return [];
  try {
    const sessions = await listFn({ limit: 100 });
    if (!Array.isArray(sessions)) return [];
    const today = new Date().toISOString().slice(0, 10);
    return sessions.map((session) => {
      const extra = session as {
        modifiedAt?: string;
        durationMinutes?: number;
      };
      const day =
        typeof extra.modifiedAt === 'string' && extra.modifiedAt.length >= 10
          ? extra.modifiedAt.slice(0, 10)
          : today;
      const minutes =
        typeof extra.durationMinutes === 'number' &&
        Number.isFinite(extra.durationMinutes) &&
        extra.durationMinutes >= 0
          ? extra.durationMinutes
          : 0;
      const projectId = session.taskId ?? 'workspace';
      return {
        sessionId: session.ref.id,
        projectId,
        projectName: projectId,
        day,
        minutes,
      };
    });
  } catch {
    return [];
  }
}
