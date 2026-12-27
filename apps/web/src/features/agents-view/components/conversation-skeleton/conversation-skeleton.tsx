import { t } from '@app/lib/i18n';
import { Skeleton } from '@ui/components/Skeleton';
import { For } from 'solid-js';

export function ConversationSkeleton(props: { rows?: number }) {
  return (
    <Skeleton.Root label={t('agentWork.loadingConversations')} class="shrink-0">
      <For each={Array.from({ length: props.rows ?? 6 })}>
        {() => (
          <div class="flex h-12 min-w-0 items-center gap-(--sidebar-label-gap) px-(--sidebar-item-inset)">
            <span class="flex size-(--sidebar-icon-slot) items-center justify-center">
              <Skeleton.Circle size={4} class="size-2" />
            </span>
            <span class="flex min-w-0 flex-1 flex-col gap-1.5">
              <Skeleton.Line size="sm" width="2/3" />
              <Skeleton.Line size="xs" width="1/2" />
            </span>
          </div>
        )}
      </For>
    </Skeleton.Root>
  );
}
