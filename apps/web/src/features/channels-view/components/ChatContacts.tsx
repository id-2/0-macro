import { useViewShell, ViewSidebar } from '@app/components/view-shell';
import type { ContactEntry } from '@app/features/contacts/core/contact-entries';
import { ContactsPane } from '@app/features/contacts/views/contacts-pane';
import { SupportChannelsLink } from '@app/features/support-desk/views/support-channel-list';
import { t } from '@app/lib/i18n';
import { pendingDirectMessageRecipient } from '@channel/primitives/pending-direct-messages';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useOptionalChannelDirectory } from '@core/context/channels';
import { useUserId } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  openDirectMessage,
  useOpenDirectMessage,
} from '@core/util/open-direct-message';
import { Tabs } from '@ui';
import { createSignal, Show } from 'solid-js';
import { useChannelsView } from '../channels-view-context';

/**
 * Switches Chat's list between conversations and contacts. The people who answer
 * as support also reach the support channels from here.
 */
export function ChatListSwitch() {
  const { list, setList } = useChannelsView();
  return (
    <div class="flex shrink-0 flex-col gap-2 px-(--sidebar-gutter) touch:px-(--mobile-chrome-gutter) touch:pt-2 touch:pb-3">
      <Tabs
        aria-label={t('contacts.listSwitch')}
        fullWidth
        size="md"
        touch="inset"
        options={[
          { value: 'chats', label: t('contacts.chats') },
          { value: 'contacts', label: t('contacts.contacts') },
        ]}
        // A list kept from when the viewer still answered as support.
        value={list() === 'contacts' ? 'contacts' : 'chats'}
        onChange={setList}
      />
      <Show when={list() !== 'contacts'}>
        <SupportChannelsLink onOpen={() => setList('support')} />
      </Show>
    </div>
  );
}

/** Contacts in the place of Chat's conversation list. */
export function ChatContacts() {
  const { mobileLayout, selectedChannel, setSelectedChannel } =
    useChannelsView();
  const shell = useViewShell();
  const viewerId = useUserId();
  const directory = useOptionalChannelDirectory();
  const openInSplit = useOpenDirectMessage();
  const { openWithSplit } = useSplitLayout();
  const [opened, setOpened] = createSignal<{
    userId: string;
    channelId: string;
  }>();
  let latest = 0;

  const activeUserId = () => {
    const channelId = selectedChannel()?.id;
    if (!channelId) return undefined;
    const last = opened();
    return last?.channelId === channelId
      ? last.userId
      : pendingDirectMessageRecipient(channelId);
  };

  const openContact = (contact: ContactEntry, event: MouseEvent) => {
    if (mobileLayout() || event.shiftKey) {
      return openInSplit(contact.userId, {
        activate: true,
        preferNewSplit: event.shiftKey,
      });
    }
    const request = ++latest;
    return openDirectMessage(
      viewerId(),
      contact.userId,
      (content) => {
        // A person chosen later wins over a slower lookup.
        if (request !== latest || content.type !== 'channel') return;
        setOpened({ userId: contact.userId, channelId: content.id });
        setSelectedChannel(
          { type: 'channel', id: content.id },
          { focusComposer: !isTouchDevice() }
        );
        if (shell.aside.isSheet()) shell.aside.collapse();
      },
      directory
    );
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
      <ContactsPane
        top={<ChatListSwitch />}
        activeUserId={activeUserId()}
        onOpen={(contact, event) =>
          fireAndForget(openContact(contact, event), 'channels-view.contact')
        }
        onComposeEmail={(email) =>
          openWithSplit(
            {
              type: 'component',
              id: 'email-compose',
              params: { initialTo: [email] },
            },
            { preferNewSplit: false }
          )
        }
      />
    </div>
  );
}
