import { toBaseRelative } from '@app/constants/routerBase';
import { isTauri } from '@core/util/platform';

/** The page sign-in starts from. */
export type SignInOrigin = Pick<Location, 'pathname' | 'search' | 'hash'>;

/** The page on screen. The native apps keep the router's location in the hash. */
export function currentPage(): SignInOrigin {
  if (!isTauri()) return window.location;
  return new URL(window.location.hash.slice(1) || '/', window.location.origin);
}

/**
 * A sign-in entry that comes back to the page it was opened from, through the
 * `redirect` the login page honors. The page's own query stays on the entry
 * too: sign-up attribution (`referral_code`) is read from there. The app's
 * root is not a page to come back to.
 */
export function signInPath(
  entry: '/login' | '/welcome',
  from: SignInOrigin = currentPage()
): string {
  const path = toBaseRelative(from.pathname);
  const params = new URLSearchParams(from.search);
  if (path !== '/') params.set('redirect', `${path}${from.search}${from.hash}`);
  const query = params.toString();
  return query ? `${entry}?${query}` : entry;
}
