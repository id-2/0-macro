import { useOperatorChannel } from '@app/features/support-desk/primitives/support-access';
import {
  SupportConversation,
  SupportConversationTitle,
} from '@app/features/support-desk/views/support-conversation';
import { HeaderIsland } from '@components/app/split-layout/components/HeaderIsland';
import { SplitHeaderLeft } from '@components/app/split-layout/components/SplitHeader';
import { type JSX, Show } from 'solid-js';

/** A support channel its viewer answers as support, opened as a block. */
export function SupportConversationBlock(props: {
  channelId: string;
  children: JSX.Element;
}) {
  const channel = useOperatorChannel(() => props.channelId);
  return (
    <Show when={channel() !== undefined} fallback={props.children}>
      <Show when={channel()}>
        {(current) => (
          <>
            <SplitHeaderLeft>
              <HeaderIsland class="shrink">
                <SupportConversationTitle channel={current()} />
              </HeaderIsland>
            </SplitHeaderLeft>
            <SupportConversation channel={current()} />
          </>
        )}
      </Show>
    </Show>
  );
}
