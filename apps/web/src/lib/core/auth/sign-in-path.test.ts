import { describe, expect, it } from 'vitest';
import { signInPath } from './sign-in-path';

const at = (pathname: string, search = '', hash = '') => ({
  pathname,
  search,
  hash,
});

/** The `redirect` a sign-in link carries, as the login page reads it. */
const redirectOf = (path: string) =>
  new URL(path, 'https://app.test').searchParams.get('redirect');

describe('signInPath', () => {
  it('comes back to the page with its query and hash', () => {
    const path = signInPath(
      '/login',
      at('/app/settings/runtimes', '?pair=ABCD-1234&tab=all', '#top')
    );

    expect(path.startsWith('/login?')).toBe(true);
    expect(redirectOf(path)).toBe(
      '/settings/runtimes?pair=ABCD-1234&tab=all#top'
    );
  });

  it('keeps sign-up attribution on the entry itself', () => {
    const path = signInPath('/welcome', at('/app/x', '?referral_code=r1'));

    expect(new URL(path, 'https://app.test').searchParams).toMatchObject(
      new URLSearchParams({
        referral_code: 'r1',
        redirect: '/x?referral_code=r1',
      })
    );
  });

  it('adds no return page at the root of the app', () => {
    expect(signInPath('/welcome', at('/app'))).toBe('/welcome');
    expect(signInPath('/login', at('/app/', '?referral_code=r1'))).toBe(
      '/login?referral_code=r1'
    );
  });
});
