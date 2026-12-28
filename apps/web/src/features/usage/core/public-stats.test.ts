import { describe, expect, it } from 'vitest';
import { readPublicStatsAccount } from './public-stats';

const answer = (status: number, body: unknown = {}) =>
  readPublicStatsAccount(Response.json(body, { status }));

describe('readPublicStatsAccount', () => {
  it('reads the choice the person saved', async () => {
    const user = { handle: 'someone', role: 'owner', visibility: 'masked' };
    expect(await answer(200, { user })).toEqual({
      state: 'signedIn',
      handle: 'someone',
      isOwner: true,
      visibility: 'masked',
    });
  });

  it('claims no choice when the site names none', async () => {
    expect(await answer(200, { user: { handle: 'someone' } })).toEqual({
      state: 'signedIn',
      handle: 'someone',
      isOwner: false,
      visibility: undefined,
    });
  });

  it('tells a signed-out person from a failing site', async () => {
    expect(await answer(200, { user: null })).toEqual({ state: 'signedOut' });
    expect(await answer(401)).toEqual({ state: 'signedOut' });
    expect(await answer(503)).toEqual({ state: 'unreachable' });
  });
});
