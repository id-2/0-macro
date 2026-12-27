import { t } from '@app/lib/i18n';
import { Tabs } from '@ui';
import type { FeedTab } from '../core/settings';

/** Everything together, only Rox, or only the community. */
export function FeedTabs(props: {
  value: FeedTab | undefined;
  onChange: (tab: FeedTab) => void;
  size: 'xs' | 'sm';
}) {
  return (
    <Tabs<FeedTab>
      aria-label={t('feed.tabsLabel')}
      size={props.size}
      options={[
        { value: 'all', label: t('feed.tabAll') },
        { value: 'rox', label: t('feed.tabRox') },
        { value: 'community', label: t('feed.tabCommunity') },
      ]}
      value={props.value}
      onChange={props.onChange}
    />
  );
}
