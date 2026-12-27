import { t } from '@app/lib/i18n';
import EmptyStateNoFilterMatchGraphic from '@design/empty-state-no-filter-match.svg';
import EmptyStateNoSearchMatchGraphic from '@design/empty-state-no-search-match.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import type { GithubLinkStatus } from '@queries/auth/github-link';
import { EmptyStatePanel } from '@ui';
import { Match, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import {
  type ReviewsScope,
  scopeMatchesViewerGithubId,
} from '../reviews-types';

const IDENTITY_SUBJECTS: Record<ReviewsScope, () => string> = {
  all: () => t('reviewsView.scopeSubjectAll'),
  authored: () => t('reviewsView.scopeSubjectAuthored'),
  assigned: () => t('reviewsView.scopeSubjectAssigned'),
  involving: () => t('reviewsView.scopeSubjectInvolving'),
  review_requests: () => t('reviewsView.scopeSubjectReviewRequests'),
};

export function ReviewsEmptyState(props: {
  scope: ReviewsScope;
  search: string;
  hasFilters: boolean;
  hasAuthorIdentity: boolean;
  githubAccountStatus?: GithubLinkStatus | 'error';
  onClearSearch: () => void;
  onClearFilters: () => void;
  /** Start the GitHub grant; `reconnect` renews an expired link. */
  onConnectGithub: (reconnect: boolean) => void;
  /** Read the GitHub account again after it could not be read. */
  onRetryGithub: () => void;
}) {
  const identityCopy = () => {
    const subject = IDENTITY_SUBJECTS[props.scope]();
    const retry = {
      label: t('reviewsView.tryAgain'),
      onClick: props.onRetryGithub,
    };
    return match(props.githubAccountStatus)
      .with('linked', () => ({
        title: t('reviewsView.identityUnavailableTitle'),
        description: t('reviewsView.identityUnavailableDescription', {
          subject,
        }),
        action: retry,
      }))
      .with('reauthentication_required', () => ({
        title: t('reviewsView.identityReconnectTitle'),
        description: t('reviewsView.identityReconnectDescription', {
          subject,
        }),
        action: {
          label: t('reviewsView.reconnectGithub'),
          onClick: () => props.onConnectGithub(true),
        },
      }))
      .with('error', () => ({
        title: t('reviewsView.identityCheckErrorTitle'),
        description: t('reviewsView.identityCheckErrorDescription', {
          subject,
        }),
        action: retry,
      }))
      .otherwise(() => ({
        title: t('reviewsView.identityConnectTitle'),
        description: t('reviewsView.identityConnectDescription', { subject }),
        action: {
          label: t('reviewsView.connectGithub'),
          onClick: () => props.onConnectGithub(false),
        },
      }));
  };
  const notConnected = () =>
    props.githubAccountStatus !== undefined &&
    props.githubAccountStatus !== 'linked';
  const Identity = () => (
    <EmptyStatePanel
      centered
      graphic={GitPullRequestIcon}
      graphicClass="size-20"
      title={identityCopy().title}
      description={identityCopy().description}
      primaryAction={identityCopy().action}
    />
  );

  return (
    <Switch>
      <Match
        when={
          scopeMatchesViewerGithubId(props.scope) && !props.hasAuthorIdentity
        }
      >
        <Identity />
      </Match>
      <Match when={props.scope === 'involving' && notConnected()}>
        <Identity />
      </Match>
      <Match when={props.search.trim()}>
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoSearchMatchGraphic}
          title={t('reviewsView.searchNoResults', {
            query: props.search.trim(),
          })}
          description={t('reviewsView.searchNoResultsDescription')}
          primaryAction={{
            label: t('reviewsView.clearSearch'),
            onClick: props.onClearSearch,
          }}
        />
      </Match>
      <Match when={props.hasFilters}>
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoFilterMatchGraphic}
          title={t('reviewsView.filtersNoResults')}
          description={t('reviewsView.filtersNoResultsDescription')}
          primaryAction={{
            label: t('reviewsView.clearFilters'),
            onClick: props.onClearFilters,
          }}
        />
      </Match>
      {/* Without GitHub nothing here means nothing was read, not none exist. */}
      <Match when={notConnected()}>
        <Identity />
      </Match>
      <Match when={props.scope === 'involving'}>
        <EmptyStatePanel
          centered
          graphic={GitPullRequestIcon}
          title={t('reviewsView.emptyInvolving')}
          description={t('reviewsView.emptyInvolvingDescription')}
        />
      </Match>
      <Match when={props.scope === 'authored'}>
        <EmptyStatePanel
          centered
          graphic={GitPullRequestIcon}
          title={t('reviewsView.emptyAuthored')}
          description={t('reviewsView.emptyAuthoredDescription')}
        />
      </Match>
      <Match when={props.scope === 'assigned'}>
        <EmptyStatePanel
          centered
          graphic={GitPullRequestIcon}
          title={t('reviewsView.emptyAssigned')}
          description={t('reviewsView.emptyAssignedDescription')}
        />
      </Match>
      <Match when={props.scope === 'review_requests'}>
        <EmptyStatePanel
          centered
          graphic={GitPullRequestIcon}
          title={t('reviewsView.emptyReviewRequests')}
          description={t('reviewsView.emptyReviewRequestsDescription')}
        />
      </Match>
      <Match when={true}>
        <EmptyStatePanel
          centered
          graphic={GitPullRequestIcon}
          title={t('reviewsView.emptyYet')}
          description={t('reviewsView.emptyYetDescription')}
        />
      </Match>
    </Switch>
  );
}
