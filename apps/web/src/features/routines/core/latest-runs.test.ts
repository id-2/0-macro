import { expect, it } from 'vitest';
import { latestRuns } from './latest-runs';
import type { RoutineRow } from './types';

function row(id: string, extra: Partial<RoutineRow> = {}): RoutineRow {
  return {
    id,
    name: id,
    createdAt: '2026-11-01T00:00:00Z',
    when: '',
    does: '',
    group: 'schedule',
    status: 'Active',
    editable: true,
    enabled: true,
    children: [],
    pausedByParent: false,
    ...extra,
  };
}
const ran = (startedAt: string) => ({
  lastRun: { startedAt, at: '', outcome: 'succeeded' as const, summary: '' },
});

it('puts runs in progress first, then the newest, and leaves out routines that never ran', () => {
  const rows = [
    row('old', ran('2026-11-02T00:00:00Z')),
    row('never'),
    row('parent', {
      ...ran('2026-11-03T00:00:00Z'),
      children: [row('created', ran('2026-11-04T00:00:00Z'))],
    }),
    row('first run', { status: 'Running' }),
  ];
  expect(latestRuns(rows).map((entry) => entry.row.id)).toEqual([
    'first run',
    'created',
    'parent',
    'old',
  ]);
});
