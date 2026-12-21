import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import GitMergeIcon from '@icon/system/regular/git-merge.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import StackIcon from '@icon/system/regular/stack.svg';
import { Tabs } from '@ui';
import type { ReviewsStatusTabId } from '../reviews-types';

/** Open, Closed (closed and merged), or All pull requests, left to right. */
export function getReviewsStatusTabs() {
  return [
    {
      value: 'open',
      label: t('reviewsView.statusOpen'),
      icon: GitPullRequestIcon,
    },
    {
      value: 'closed',
      label: t('reviewsView.statusClosed'),
      icon: GitMergeIcon,
    },
    {
      value: 'all',
      label: t('reviewsView.statusAll'),
      icon: StackIcon,
    },
  ] as const satisfies readonly {
    value: ReviewsStatusTabId;
    label: string;
    icon: unknown;
  }[];
}

/** Open, Closed (closed and merged), or All pull requests. */
export function ReviewsStatusTabs(props: {
  value: ReviewsStatusTabId | undefined;
  onChange: (value: ReviewsStatusTabId) => void;
  /** Icons alone, each named by its tooltip, when the header runs short. */
  iconOnly?: boolean;
  class?: string;
  ref?: (element: HTMLElement) => void;
}) {
  return (
    <Tabs
      ref={props.ref}
      aria-label={t('reviewsView.statusLabel')}
      touch="inset"
      fullWidth={isTouchDevice()}
      iconOnly={props.iconOnly}
      class={props.class}
      options={[...getReviewsStatusTabs()]}
      value={props.value}
      onChange={props.onChange}
    />
  );
}
