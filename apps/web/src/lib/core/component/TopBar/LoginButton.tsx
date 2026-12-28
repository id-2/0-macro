import { ROUTER_BASE } from '@app/constants/routerBase';
import { t } from '@app/lib/i18n';
import { useIsAuthenticated } from '@core/auth';
import { signInPath } from '@core/auth/sign-in-path';
import { isTauri } from '@core/util/platform';
import { useNavigate } from '@solidjs/router';
import { Button } from '@ui';

/** Open sign-in from outside a component, coming back to this page. */
export function openLoginModal() {
  const isAuthenticated = useIsAuthenticated();
  if (isAuthenticated()) return;

  const path = signInPath('/login');
  if (isTauri()) window.location.hash = path;
  else window.location.href = `${window.location.origin}${ROUTER_BASE}${path}`;
}

/** Sign in or sign up, coming back to the page the buttons are on. */
export function LoginButton() {
  const navigate = useNavigate();
  return (
    <div class="flex gap-2 justify-center w-max items-center">
      <Button
        variant="secondary"
        size="sm"
        onClick={() => navigate(signInPath('/login'))}
      >
        {t('signIn.logIn')}
      </Button>
      <span class="text-xs text-ink-muted italic">{t('signIn.or')}</span>
      <Button
        variant="primary"
        size="sm"
        onClick={() => navigate(signInPath('/welcome'))}
      >
        {t('signIn.signUp')}
      </Button>
    </div>
  );
}
