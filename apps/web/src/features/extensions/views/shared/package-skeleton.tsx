import { t } from '@app/lib/i18n';
import { Skeleton } from '@ui';

/** The open card's shape while its release loads. */
export function PackageSkeleton() {
  return (
    <Skeleton.List
      label={t('extensions.loadingCard')}
      count={6}
      class="mx-auto max-w-5xl"
    />
  );
}
