import {
  useViewShell,
  ViewShell,
  ViewSidebar,
} from '@app/components/view-shell';
import {
  useOperatorChannel,
  useSupportViewer,
} from '@app/features/support-desk/primitives/support-access';
import { SupportChannelList } from '@app/features/support-desk/views/support-channel-list';
import {
  SupportConversation,
  SupportConversationTitle,
} from '@app/features/support-desk/views/support-conversation';
import { t } from '@app/lib/i18n';
import { ChannelDetailLayout } from '@channel/Channel/ChannelDetailLayout';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import type { SupportChannel } from '@service-storage/support';
import { type JSX, Show } from 'solid-js';
import { useChannelsView } from '../channels-view-context';
import { ChatContacts, ChatListSwitch } from './ChatContacts';

/** Chat's list pane: the conversations, or the list chosen in their place. */
export function ChatListPane(props: { chats: JSX.Element }) {
  const { list } = useChannelsView();
  const support = useSupportViewer();
  return (
    <Show
      when={list() === 'contacts'}
      fallback={
        <Show
          when={list() === 'support' && support()?.isOperator}
          fallback={props.chats}
        >
          <ChatSupport />
        </Show>
      }
    >
      <ChatContacts />
    </Show>
  );
}

/** Support channels in the place of Chat's conversation list. */
function ChatSupport() {
  const { mobileLayout, selectedChannel, setSelectedChannel } =
    useChannelsView();
  const shell = useViewShell();
  const { openWithSplit } = useSplitLayout();

  const open = (channel: SupportChannel, event: MouseEvent) => {
    const content = { type: 'channel', id: channel.channelId } as const;
    if (mobileLayout() || event.shiftKey) {
      openWithSplit(content, {
        activate: true,
        preferNewSplit: event.shiftKey,
      });
      return;
    }
    setSelectedChannel(content);
    if (shell.aside.isSheet()) shell.aside.collapse();
  };

  return (
    <div class="flex size-full min-h-0 flex-col bg-panel">
      <Show when={!isTouchDevice()}>
        <ViewSidebar.Header>
          <div class="flex min-w-0 items-center gap-1">
            <ViewSidebar.CloseButton />
            <ViewSidebar.Title>{t('channelSections.chat')}</ViewSidebar.Title>
          </div>
        </ViewSidebar.Header>
      </Show>
      <SupportChannelList
        top={<ChatListSwitch />}
        activeChannelId={selectedChannel()?.id}
        onOpen={open}
      />
    </div>
  );
}

/**
 * Chat's detail for a support channel its viewer answers as support. They
 * aren't a member of it, so the ordinary conversation would refuse them.
 */
export function SupportOr(props: { children: JSX.Element }) {
  const { list, selectedChannel } = useChannelsView();
  const channel = useOperatorChannel(
    () => selectedChannel()?.id,
    () => list() === 'support'
  );
  const channelId = () => channel()?.channelId;
  return (
    <Show when={channelId()} keyed fallback={props.children}>
      <ChannelDetailLayout
        scrollBehindHeader
        header={
          <ViewShell.TopBar class="gap-3 py-0 touch:flex touch:h-10 touch:px-0 touch:py-0">
            <ViewShell.TopBarTitle class="px-3">
              <Show when={channel()}>
                {(current) => <SupportConversationTitle channel={current()} />}
              </Show>
            </ViewShell.TopBarTitle>
          </ViewShell.TopBar>
        }
      >
        <Show when={channel()}>
          {(current) => <SupportConversation channel={current()} />}
        </Show>
      </ChannelDetailLayout>
    </Show>
  );
}
