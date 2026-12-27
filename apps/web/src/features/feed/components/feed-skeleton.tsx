import { t } from '@app/lib/i18n';
import { Skeleton } from '@ui';
import { Index } from 'solid-js';

/** Posts while they load. */
export function FeedSkeleton(props: { rows: number }) {
  return (
    <Skeleton.Root label={t('feed.loading')} class="w-full">
      <Index each={Array.from({ length: props.rows })}>
        {() => (
          <div class="flex flex-col gap-1.5 py-2.5">
            <Skeleton.Line class="w-3/4" />
            <Skeleton.Line class="w-2/5" />
          </div>
        )}
      </Index>
    </Skeleton.Root>
  );
}
