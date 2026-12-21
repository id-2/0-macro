import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { Skeleton } from '@ui';

/** Scheduling while its code loads: booking links beside the link's settings. */
export function BookingLinksViewSkeleton() {
  return (
    <ViewSkeleton.Root
      asidePreferenceKey="booking-links"
      main={{ preferredWidth: 720 }}
    >
      <ViewSkeleton.Sidebar title={t('scheduling.title')} />
      <ViewSkeleton.Main>
        <Skeleton.Section
          label={t('scheduling.loadingBookingLink')}
          count={6}
          class="gap-3 p-6"
        />
      </ViewSkeleton.Main>
    </ViewSkeleton.Root>
  );
}
