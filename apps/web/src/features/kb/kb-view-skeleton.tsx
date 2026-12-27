import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';

/** The knowledge base while its code loads: the collections sidebar beside the records. */
export function KbViewSkeleton() {
  return (
    <ViewSkeleton.Root asidePreferenceKey="kb">
      <ViewSkeleton.Sidebar
        title={t('kb.title')}
        createLabel={t('kb.actionQuickNote')}
      />
      <ViewSkeleton.Main />
    </ViewSkeleton.Root>
  );
}
