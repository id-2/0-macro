import { t } from '@app/lib/i18n';
import { useIsAuthenticated } from '@core/auth';
import { signInPath } from '@core/auth/sign-in-path';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { useLocation, useNavigate } from '@solidjs/router';
import { Button } from '@ui';

export function openLoginModal() {
  const isAuthenticated = useIsAuthenticated();
  if (isAuthenticated()) return;

  const params = new URLSearchParams(window.location.search);
  const queryString = params.size > 0 ? `?${params.toString()}` : '';
  window.location.href = `${window.location.origin}/app/login${queryString}`;
}

/** Sign in or sign up, coming back to the page the buttons are on. */
export function LoginButton() {
  const navigate = useNavigate();
  const location = useLocation();
  // The native router keeps its location in the hash.
  const from = () => (isNativeMobilePlatform() ? location : window.location);
  return (
    <div class="flex gap-2 justify-center w-max items-center">
      <Button
        variant="secondary"
        size="sm"
        onClick={() => navigate(signInPath('/login', from()))}
      >
        {t('signIn.logIn')}
      </Button>
      <span class="text-xs text-ink-muted italic">{t('signIn.or')}</span>
      <Button
        variant="primary"
        size="sm"
        onClick={() => navigate(signInPath('/welcome', from()))}
      >
        {t('signIn.signUp')}
      </Button>
    </div>
  );
}
