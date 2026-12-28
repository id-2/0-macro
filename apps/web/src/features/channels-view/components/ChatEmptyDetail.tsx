import { ViewShell, ViewSidebar } from '@app/components/view-shell';
import {
  runCreateAction,
  useCreatableEnabled,
} from '@app/features/command/Launcher';
import { useSupportViewer } from '@app/features/support-desk/primitives/support-access';
import { TutorialPill } from '@app/features/video-tutorials';
import { t } from '@app/lib/i18n';
import { openNewChannelModal } from '@channel/CreateChannelModal';
import EmptyStateChannelsGraphic from '@design/empty-state-channels.svg';
import HashIcon from '@icon/system/regular/hash.svg';
import MessageIcon from '@icon/system/regular/pencil-line.svg';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { useChannelsView } from '../channels-view-context';

/** Chat with no conversation open: the ways to start one. */
export function ChatEmptyDetail() {
  const { list, setList } = useChannelsView();
  const isCreatableEnabled = useCreatableEnabled();
  const support = useSupportViewer();
  const choosingContact = () => list() === 'contacts';
  const answering = () => list() === 'support' && support()?.isOperator;
  const heading = () => {
    if (answering()) return t('supportDesk.choose');
    if (choosingContact()) return t('contacts.chooseContact');
    return t('channelsUi.selectConversation');
  };
  const hint = () => {
    if (answering()) return t('supportDesk.chooseHint');
    if (choosingContact()) return t('contacts.chooseContactHint');
    return t('channelsUi.emptyHint');
  };

  return (
    <>
      <ViewShell.TopBar>
        <ViewSidebar.Title caret={false}>
          {t('channelSections.chat')}
        </ViewSidebar.Title>
      </ViewShell.TopBar>
      <div class="flex min-h-0 flex-1 items-center justify-center overflow-y-auto px-6 py-8 text-center">
        <div class="flex max-w-sm flex-col items-center gap-2">
          <EmptyStateChannelsGraphic
            aria-hidden="true"
            class="mb-2 size-32 text-ink-muted"
          />
          <h2 class="text-base font-medium text-ink">{heading()}</h2>
          <p class="text-sm leading-5 text-balance text-ink-muted">{hint()}</p>
          <Show when={!answering() && isCreatableEnabled('channel')}>
            <div class="mt-3 flex flex-wrap justify-center gap-2">
              <Button
                variant="primary"
                size="md"
                onClick={() => runCreateAction('channel')}
              >
                <MessageIcon class="size-4" />
                {t('channelsUi.startMessage')}
              </Button>
              <Button
                variant="secondary"
                size="md"
                onClick={openNewChannelModal}
              >
                <HashIcon class="size-4" />
                {t('channelsUi.createChannel')}
              </Button>
            </div>
          </Show>
          <Show when={!answering() && !choosingContact()}>
            <Button
              variant="ghost"
              size="md"
              onClick={() => setList('contacts')}
            >
              {t('channelsUi.openContacts')}
            </Button>
          </Show>
          <TutorialPill tutorial="chat" class="mt-2" />
        </div>
      </div>
    </>
  );
}
