import { PULL_REQUEST_REPOSITORIES_PROMOTION as COPY } from '@app/features/sidebar-promotion/core/promotions';
import { createLastKnown } from '@app/features/sidebar-promotion/primitives/last-known';
import {
  allOf,
  SidebarPromotion,
} from '@app/features/sidebar-promotion/sidebar-promotion';
import { t } from '@app/lib/i18n';
import { SERVER_HOSTS } from '@core/constant/servers';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { useGithubLinkStatusQuery } from '@queries/auth';
import { untrack } from 'solid-js';
import { match } from 'ts-pattern';
import { z } from 'zod';
import { createGithubConnect } from '../primitives/create-github-connect';

/** The GitHub App install page, where orgs and repositories are chosen. */
const GITHUB_APP_INSTALL_URL = `${SERVER_HOSTS['document-storage-service']}/github/install-sync`;

/**
 * The Pull requests sidebar's prompt to sync more GitHub orgs and
 * repositories. The app install callback needs a linked account, so until
 * one exists the card links the account first, like Settings → GitHub.
 */
export function RepositoriesPromotion(props: { class?: string }) {
  const githubLink = useGithubLinkStatusQuery();
  const authorize = createGithubConnect();
  const userId = useUserId();
  // Gate the status read so a pending query never suspends the sidebar; until
  // it loads, the card keeps the status this browser last saw.
  const status = createLastKnown(
    'pull-request-repositories:github',
    untrack(userId),
    () => (githubLink.isPending ? undefined : githubLink.data?.status),
    z.enum(['linked', 'reauthentication_required', 'unlinked'])
  );

  const action = () =>
    match(status())
      .with('linked', () => ({
        label: COPY.action,
        onClick: () =>
          window.open(GITHUB_APP_INSTALL_URL, '_blank', 'noopener'),
      }))
      .with('reauthentication_required', () => ({
        label: COPY.reconnectAction,
        onClick: () =>
          fireAndForget(authorize(true), 'sidebar-promotion.github'),
      }))
      .otherwise(() => ({
        label: COPY.connectAction,
        onClick: () =>
          fireAndForget(authorize(false), 'sidebar-promotion.github'),
      }));

  return (
    <SidebarPromotion
      id={COPY.id}
      applies={allOf(status() === undefined ? undefined : true)}
      logos={COPY.logos}
      headline={COPY.headline}
      pitch={COPY.pitch}
      class={props.class}
      dismissLabel={t('reviewsView.dismissPromotion', {
        name: COPY.headline,
      })}
      action={action()}
    />
  );
}
