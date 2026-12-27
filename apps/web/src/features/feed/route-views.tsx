import { t } from '@app/lib/i18n';
import { SplitHeaderLeft } from '@components/app/split-layout/components/SplitHeader';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { FeedScreen } from './views/feed-screen';

export const FeedRouteView = withAuth(() => {
  usePageViewTracking('feed');
  return (
    <div class="flex size-full min-h-0 flex-col bg-panel text-ink">
      <SplitHeaderLeft>
        <h1 class="text-[13px] font-light text-ink">{t('feed.title')}</h1>
      </SplitHeaderLeft>
      <FeedScreen surface="page" />
    </div>
  );
});
