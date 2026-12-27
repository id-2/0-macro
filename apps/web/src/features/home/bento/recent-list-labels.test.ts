import { describe, expect, it } from 'vitest';
import { recentListLabels } from './recent-list-labels';

const EMPTY = { entities: [], groups: undefined };
const loaded = {
  data: EMPTY,
  error: null,
  fetchError: null,
  isPending: false,
  isFetching: false,
  hasPageData: true,
};

describe('recentListLabels', () => {
  it('calls the list empty only once the server has answered', () => {
    expect(recentListLabels(loaded).pending).toBeUndefined();
    expect(
      recentListLabels({ ...loaded, hasPageData: false, isFetching: true })
        .pending
    ).toBe('Загрузка…');
  });

  it('does not read rows while the first request is pending', () => {
    const pending = {
      ...loaded,
      isPending: true,
      hasPageData: false,
      get data(): typeof EMPTY {
        throw new Error('not readable yet');
      },
    };
    expect(recentListLabels(pending)).toEqual({
      sync: 'Обновление…',
      pending: 'Загрузка…',
    });
  });

  it('reports a network failure that the cached list hides', () => {
    const fetchError = new Error('offline');
    expect(recentListLabels({ ...loaded, fetchError })).toEqual({
      sync: 'Не удалось обновить',
    });
    expect(
      recentListLabels({ ...loaded, hasPageData: false, fetchError })
    ).toEqual({
      sync: 'Не удалось обновить',
      pending: 'Не удалось загрузить',
    });
  });
});
