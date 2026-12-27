import { describe, expect, it } from 'vitest';
import { homeListStatus } from './home-list-state';

const EMPTY = { entities: [] };
const ROWS = { entities: ['row'] };
const answered = {
  data: EMPTY,
  error: null,
  fetchError: null,
  isPending: false,
  hasPageData: true,
};

describe('homeListStatus', () => {
  it('calls a list empty only once the server has answered', () => {
    expect(homeListStatus(answered)).toEqual({ status: 'ready', stale: false });
    expect(homeListStatus({ ...answered, hasPageData: false }).status).toBe(
      'loading'
    );
  });

  it('does not read rows while the first request is pending', () => {
    const pending = {
      ...answered,
      isPending: true,
      hasPageData: false,
      get data(): typeof EMPTY {
        throw new Error('not readable yet');
      },
    };
    expect(homeListStatus(pending).status).toBe('loading');
  });

  it('keeps saved rows on screen and says they are stale', () => {
    const fetchError = new Error('offline');
    expect(
      homeListStatus({
        ...answered,
        data: ROWS,
        hasPageData: false,
        fetchError,
      })
    ).toEqual({ status: 'ready', stale: true });
    expect(
      homeListStatus({ ...answered, hasPageData: false, fetchError }).status
    ).toBe('error');
  });
});
