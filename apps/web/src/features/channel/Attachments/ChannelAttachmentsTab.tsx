import { t } from '@app/lib/i18n';
import { Skeleton } from '@ui';
import { For, Suspense } from 'solid-js';
import { ChannelAttachmentEntitySection } from './ChannelAttachmentEntitySection';
import { ChannelAttachmentMediaSection } from './ChannelAttachmentMediaSection';

const MEDIA_TILES = Array.from({ length: 8 });

export function ChannelAttachmentsTab(props: { channelId: string }) {
  return (
    <div class="relative flex-1 min-h-0 h-full overflow-hidden flex justify-center p-2">
      <div class="macro-message-width size-full flex flex-col gap-2 overflow-hidden">
        <Suspense
          fallback={
            <Skeleton.Root
              label={t('channelView.loadingMedia')}
              class="grid grid-cols-4 gap-1 p-2"
            >
              <For each={MEDIA_TILES}>
                {() => <Skeleton.Box aspect="1/1" radius="sm" />}
              </For>
            </Skeleton.Root>
          }
        >
          <ChannelAttachmentMediaSection channelId={props.channelId} />
        </Suspense>
        <Suspense
          fallback={
            <Skeleton.List
              label={t('channelView.loadingDocuments')}
              variant="entity"
              count={4}
            />
          }
        >
          <ChannelAttachmentEntitySection channelId={props.channelId} />
        </Suspense>
      </div>
    </div>
  );
}
