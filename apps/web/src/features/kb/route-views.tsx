import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import {
  AppView,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { useLocation } from '@solidjs/router';
import { createMemo } from 'solid-js';
import { KbView } from './views/KbView';

function KbViewSkeleton() {
  return (
    <ViewSkeleton.Sidebar
      title={t('kb.title')}
      createLabel={t('kb.actionQuickNote')}
    />
  );
}

export const KbRouteView = withAuth(() => {
  const location = useLocation();
  const initial = createMemo(() => {
    const params = new URLSearchParams(location.search);
    return {
      recordId: params.get('record') ?? undefined,
      databaseId: params.get('database') ?? undefined,
      groupId: params.get('group') ?? undefined,
      smartGroupId: params.get('smartGroup') ?? undefined,
    };
  });

  return (
    <AppView id="kb">
      <KbView initial={initial()} />
    </AppView>
  );
}, KbViewSkeleton);
