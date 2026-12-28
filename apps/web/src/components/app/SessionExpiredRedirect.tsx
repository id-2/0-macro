import { ROUTER_BASE, toBaseRelative } from '@app/constants/routerBase';
import { reloadApp } from '@app/observability/reload';
import { clearLocalAuthSession } from '@core/auth/logout';
import { signInPath } from '@core/auth/sign-in-path';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { confirmSessionExpired } from '@core/util/fetchWithToken';
import { isTauri } from '@core/util/platform';
import { thrownResultErrorHasCode } from '@core/util/result';
import { authKeys, invalidateUserInfo } from '@queries/auth/user-info';
import { queryClient } from '@queries/client';
import { Navigate, useLocation, useNavigate } from '@solidjs/router';
import { createResource, Show } from 'solid-js';

export function getCurrentQueryString(routerSearch: string) {
  const params = new URLSearchParams(
    isNativeMobilePlatform() ? routerSearch : window.location.search
  );
  return params.toString().length > 0 ? `?${params.toString()}` : '';
}

/**
 * Sends a session the server rejected to a newly loaded sign-in, after
 * confirming it with a fresh refresh; the base path and the app chrome render
 * it on a stale login. The base path goes to /welcome; any other page goes to
 * /login, which comes back to it, so a pairing or shared link survives.
 */
export function SessionExpiredRedirect() {
  const location = useLocation();
  const navigate = useNavigate();
  const signIn = () => {
    // The native router keeps its location in the hash.
    const from = isNativeMobilePlatform() ? location : window.location;
    const entry = toBaseRelative(from.pathname) === '/' ? '/welcome' : '/login';
    return signInPath(entry, from);
  };
  // The UNAUTHORIZED that got us here can come from a latched refresh failure
  // without the server ever being consulted, so confirm with a fresh refresh
  // before destroying local session state. If the session turns out to be
  // alive, refetch user-info instead and only treat a repeat 401 as real.
  const [expired] = createResource(async () => {
    if (!(await confirmSessionExpired())) {
      await invalidateUserInfo();
      const stillUnauthorized = thrownResultErrorHasCode(
        queryClient.getQueryState(authKeys.userInfo.queryKey)?.error,
        'UNAUTHORIZED'
      );
      if (!stillUnauthorized) return false;
    }
    const destination = signIn();
    await clearLocalAuthSession('session-expired').catch((error) => {
      console.error('Failed to clear local auth session', error);
    });
    // End this document, as sign-out does: the cleared email draft session
    // can never reopen in it, so signing back in here would leave email
    // locked. The clear can unmount this component, so this cannot wait for
    // an effect.
    if (isTauri()) {
      navigate(destination, { replace: true });
      reloadApp('logout');
    } else {
      window.location.replace(`${ROUTER_BASE}${destination}`);
    }
    return true;
  });

  return (
    <Show when={expired()}>
      <Navigate href={signIn()} />
    </Show>
  );
}
