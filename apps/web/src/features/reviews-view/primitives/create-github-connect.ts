import { t } from '@app/lib/i18n';
import { authorizeGithub } from '@core/auth/authorize-github';
import { toast } from '@core/component/Toast/Toast';
import {
  useInitGithubLinkMutation,
  useReauthenticateGithubMutation,
} from '@queries/auth';

/**
 * Starts the GitHub grant pull requests are matched by. Settings → GitHub runs
 * the same two grants: an expired link is reauthenticated, not linked again.
 */
export function createGithubConnect() {
  const initGithubLink = useInitGithubLinkMutation();
  const reauthenticateGithub = useReauthenticateGithubMutation();

  return async (reconnect: boolean) => {
    const failure = () =>
      reconnect
        ? t('reviewsView.reconnectGithubFailed')
        : t('reviewsView.connectGithubFailed');
    try {
      await authorizeGithub(
        (callbackUrl) =>
          reconnect
            ? reauthenticateGithub.mutateAsync(callbackUrl)
            : initGithubLink.mutateAsync(callbackUrl),
        failure()
      );
    } catch {
      toast.failure(failure());
    }
  };
}
