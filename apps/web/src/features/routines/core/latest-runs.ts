import type { RoutineRow } from './types';

export type LatestRun = {
  row: RoutineRow;
  /** Its last finished run; absent while the first one is in progress. */
  run?: NonNullable<RoutineRow['lastRun']>;
  running: boolean;
};

/**
 * Every routine that has run, those its runs created included, with its
 * latest run: runs in progress first, then the newest.
 */
export function latestRuns(rows: readonly RoutineRow[]): LatestRun[] {
  const startedAt = (run: LatestRun) =>
    run.running
      ? Number.POSITIVE_INFINITY
      : Date.parse(run.run?.startedAt ?? '') || 0;
  return rows
    .flatMap((row) => [row, ...row.children])
    .map((row) => ({
      row,
      run: row.lastRun,
      running: row.status === 'Running',
    }))
    .filter((entry) => entry.running || entry.run)
    .sort((a, b) => {
      const [first, second] = [startedAt(a), startedAt(b)];
      return first === second ? 0 : second - first;
    });
}
