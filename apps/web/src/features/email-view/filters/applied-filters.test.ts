import { expect, it } from 'vitest';
import { appliedFilterNames } from './applied-filters';

const GROUPS = [
  {
    id: 'status',
    label: 'Status',
    options: [
      { id: 'unread', label: 'Unread' },
      { id: 'starred', label: 'Starred' },
    ],
  },
  { id: 'from', label: 'From', options: [{ id: 'ada', label: 'Ada' }] },
];

it('names only the groups that narrow the folder, in menu order', () => {
  const selected: Record<string, string[]> = {
    status: ['starred', 'unread'],
    from: [],
  };
  expect(appliedFilterNames(GROUPS, (id) => selected[id])).toEqual([
    { id: 'status', label: 'Status', value: 'Unread, Starred' },
  ]);
});

it('leaves out a selection whose option is gone', () => {
  expect(appliedFilterNames(GROUPS, () => ['deleted'])).toEqual([]);
});
