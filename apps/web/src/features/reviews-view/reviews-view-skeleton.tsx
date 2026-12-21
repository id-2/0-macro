import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';

/** Reviews while its code loads: the scopes sidebar and the searchable list. */
export function ReviewsViewSkeleton() {
  return (
    <ViewSkeleton.Root asidePreferenceKey="reviews">
      <ViewSkeleton.Sidebar
        title={t('reviewsView.reviewsTitle')}
        createLabel={t('reviewsView.newReview')}
      />
      <ViewSkeleton.Main
        title={t('reviewsView.involvesMe')}
        tabs={[
          `• ${t('reviewsView.statusOpen')}`,
          `• ${t('reviewsView.statusClosed')}`,
          `• ${t('reviewsView.statusAll')}`,
        ]}
        controls={[1, 2, 1, `+ ${t('reviewsView.newReview')} ⌄`, 1]}
        searchPlaceholder={t('reviewsView.searchReviews')}
      />
    </ViewSkeleton.Root>
  );
}
