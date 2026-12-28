import { toBaseRelative } from '@app/constants/routerBase';

/** The page sign-in starts from: `window.location` or the router's location. */
export type SignInOrigin = Pick<Location, 'pathname' | 'search' | 'hash'>;

/**
 * A sign-in entry that comes back to the page it was opened from, through the
 * `redirect` the login page honors. The page's own query stays on the entry
 * too: sign-up attribution (`referral_code`) is read from there. The app's
 * root is not a page to come back to.
 */
export function signInPath(
  entry: '/login' | '/welcome',
  from: SignInOrigin
): string {
  const path = toBaseRelative(from.pathname);
  const params = new URLSearchParams(from.search);
  if (path !== '/') params.set('redirect', `${path}${from.search}${from.hash}`);
  const query = params.toString();
  return query ? `${entry}?${query}` : entry;
}
