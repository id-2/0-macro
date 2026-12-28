import {
  createSoupGroupHeaderRow,
  createSoupLoadMoreRow,
} from '@app/features/soup/collection/rows';
import { describe, expect, it } from 'vitest';
import { taskResultCount } from './task-result-count';

const task = (id: string, groupId?: string) => ({
  kind: 'entity' as const,
  id: `${groupId ?? ''}:${id}`,
  entity: { id, type: 'document' as const },
  ...(groupId && { groupId }),
});
const header = (id: string, count?: number) =>
  createSoupGroupHeaderRow({ id, label: id, count });

describe('taskResultCount', () => {
  it('adds up group sizes, not only the tasks loaded so far', () => {
    const rows = [header('todo', 40), task('a', 'todo'), header('done', 2)];
    expect(taskResultCount(rows, { repeats: false, hasMore: true })).toEqual({
      value: 42,
      hasMore: false,
    });
  });

  it('counts a task listed under two assignees once', () => {
    const rows = [
      header('ann', 1),
      task('a', 'ann'),
      header('bob', 2),
      task('a', 'bob'),
      task('b', 'bob'),
    ];
    expect(taskResultCount(rows, { repeats: true, hasMore: false })).toEqual({
      value: 2,
      hasMore: false,
    });
  });

  it('says a flat list has more until its last page loaded', () => {
    const rows = [task('a'), task('b')];
    expect(taskResultCount(rows, { repeats: false, hasMore: true })).toEqual({
      value: 2,
      hasMore: true,
    });
    const more = createSoupLoadMoreRow({
      scopeId: 'tasks',
      label: 'More',
      isLoading: false,
    });
    expect(
      taskResultCount([...rows, more], { repeats: false, hasMore: false })
        .hasMore
    ).toBe(true);
  });

  it('counts loaded tasks when a group has no known size, as in search', () => {
    const rows = [header('todo'), task('a', 'todo')];
    expect(
      taskResultCount(rows, { repeats: false, hasMore: false }).value
    ).toBe(1);
  });
});
