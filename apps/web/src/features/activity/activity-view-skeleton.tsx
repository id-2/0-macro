import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { ActivityFeedSkeleton } from './components/activity-feed-skeleton';

/** Activity while its code loads: the header with its scope tabs and the feed. */
export function ActivityViewSkeleton() {
  return (
    <ViewSkeleton.Root asidePreferenceKey="activity" aside={false}>
      <ViewSkeleton.Main
        title={t('activity.title')}
        tabs={[t('activity.scopeMine'), t('activity.scopeTeam')]}
      >
        <ActivityFeedSkeleton label={t('activity.loading')} count={10} />
      </ViewSkeleton.Main>
    </ViewSkeleton.Root>
  );
}
