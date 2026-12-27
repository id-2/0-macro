import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Skeleton } from '@ui/components/Skeleton';
import { Show } from 'solid-js';
import { PrPageMobileSkeleton } from './views/mobile/pr-page-skeleton';
import { PrPageSkeleton } from './views/pr-page-skeleton';

/**
 * A pull request page before its code and data arrive, in the loaded page's
 * geometry and built from the pieces the page shows while its data loads, so
 * it appears in one step. Switches by device once, as `PrPage` does.
 */
export function PrViewSkeleton() {
  return (
    <Skeleton.Root
<<<<<<< HEAD
      label={t('prPage.loadingPullRequest')}
||||||| 969dd62ca1
      label="Loading pull request"
=======
      label={t('prPage.loading')}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
      delay={0}
      class="flex size-full min-h-0 min-w-0 flex-col overflow-hidden bg-panel @container/pr-page"
    >
      <Show when={isTouchDevice()} fallback={<PrPageSkeleton />}>
        <PrPageMobileSkeleton />
      </Show>
    </Skeleton.Root>
  );
}
