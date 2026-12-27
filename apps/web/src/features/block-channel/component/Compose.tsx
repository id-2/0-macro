import { useAgentDmRecipients } from '@app/features/agent-dms/agent-dm-recipients';
import { t } from '@app/lib/i18n';
import { channelListName } from '@channel/group-chat-name';
import { buildPostMessageRequest, type InputSnapshot } from '@channel/Input';
import { DraftComposer } from '@channel/Input/DraftComposer';
import {
  createMessageRecipients,
  postToExistingChannel,
} from '@channel/message-recipients';
import { SplitHeaderLeft } from '@components/app/split-layout/components/SplitHeader';
import {
  SplitHeaderBadge,
  StaticSplitLabel,
} from '@components/app/split-layout/components/SplitLabel';
import { SplitToolbarLeft } from '@components/app/split-layout/components/SplitToolbar';
import { RecipientSelector } from '@core/component/RecipientSelector';
import { ENABLE_AGENT_DMS } from '@core/constant/featureFlags';
import { getDisplayName, tryRoxId } from '@core/user';
import { useSendMessageToPeople } from '@core/util/channels';
import { getDestinationFromOptions } from '@core/util/destination';
import { fireAndForget } from '@core/util/fireAndForget';
import InfoIcon from '@icon/system/regular/info.svg';
import PaperPlaneTiltIcon from '@icon/system/regular/paper-plane-tilt.svg';
import { useCreateChannelMutation } from '@queries/channel/channels';
import { useGetOrCreateDirectMessageMutation } from '@queries/channel/get-or-create-dm';
import { createEffect, createMemo, createSignal, on, Show } from 'solid-js';

export function ChannelCompose() {
  const [channelName, setChannelName] = createSignal<string>('');

  const agentOptions = ENABLE_AGENT_DMS ? useAgentDmRecipients() : () => [];
  const messageRecipients = createMessageRecipients();
  const selectedRecipients = messageRecipients.selected;
  const selectedChannel = messageRecipients.selectedChannel;

  // A typed address no known person has: sending the message emails an invite.
  const invitedEmails = createMemo(() =>
    selectedRecipients().flatMap((recipient) =>
      recipient.kind === 'custom' ? [recipient.data.email] : []
    )
  );

  const selectedRecipientCount = createMemo(() => selectedRecipients().length);

  createEffect(
    on(selectedRecipientCount, (current, prev) => {
      if (prev === 1 && current === 2) {
        setChannelName('');
      } else if (prev === 1 && current === 0) {
        setChannelName('');
      }
    })
  );

  const dmUserId = createMemo(() => {
    if (selectedRecipients().length === 1) {
      return selectedRecipients()[0].data.id;
    }
    return undefined;
  });

  const dmUserName = createMemo(() => {
    const recipient = selectedRecipients()[0];
    if (recipient?.kind === 'agent') return recipient.data.name;
    const id = dmUserId();
    return id ? getDisplayName(tryRoxId(id)) : undefined;
  });

  const [triedToSubmit, _setTriedToSubmit] = createSignal(false);

  const previewName = createMemo(() => {
    const recipients = selectedRecipients();
    const channel = selectedChannel();
    if (channel) {
      return channelListName({
        name: channel.data.name ?? '',
        channelType: channel.data.channel_type,
      });
    }
    if (recipients.length === 0) {
      return t('channelsUi.draftMessage');
    } else if (recipients.length === 1) {
      const dmName = dmUserName();
      return dmName
        ? t('channelsUi.dmWith', { name: dmName })
        : t('channelsUi.draftMessage');
    } else {
      const names = recipients
        .slice(0, 2)
        .map((r) => {
          if (r.kind === 'agent' || r.kind === 'channel') return r.data.name;
          if (r.kind === 'user') {
            return getDisplayName(tryRoxId(r.data.id));
          }
          return r.data.email || t('channelsUi.unknownPerson');
        })
        .filter(Boolean);

      if (recipients.length > 2) {
        return t('channelsUi.groupWithOthers', { names: names.join(', ') });
      } else {
        return t('channelsUi.groupWith', { names: names.join(', ') });
      }
    }
  });

  const { sendToUsers, sendToChannel } = useSendMessageToPeople();
  const createChannelMutation = useCreateChannelMutation();
  const createDm = useGetOrCreateDirectMessageMutation();

  async function handleSend(snapshot: InputSnapshot) {
    const recipients = selectedRecipients();

    if (recipients.length === 0) {
      throw new Error(t('channelsUi.recipientRequired'));
    }

    const destination = getDestinationFromOptions(recipients);
    const { content, mentions, attachments } = buildPostMessageRequest({
      snapshot,
    });

    if (destination.type === 'channel') {
      const sent = await postToExistingChannel(sendToChannel, {
        span: 'channels.compose_send_to_channel',
        referredFrom: 'launcher',
        channelId: destination.id,
        content,
        mentions,
        attachments,
      });
      // The message is in: a failed navigation must not keep the draft, or
      // sending it again would post it twice.
      fireAndForget(sent.navigateToChannel(), 'channel-compose');
      return;
    }

    const persona = recipients.find((recipient) => recipient.kind === 'agent');
    if (persona) {
      const dm = await createDm.mutateAsync({
        recipient_id: `bot|${persona.data.id}`,
      });
      const sent = await sendToChannel({
        channelId: dm.channel_id,
        content,
        mentions,
        attachments,
        navigate: {
          navigate: true,
          mergeHistory: true,
          referredFrom: 'launcher',
        },
      });
      if (!sent) throw new Error(t('channelsUi.sendFailed'));
      return;
    }
    if (
      destination.type === 'users' &&
      channelName() &&
      destination.users.length > 1
    ) {
      const { id } = await createChannelMutation.mutateAsync({
        channel_type: 'private',
        name: channelName() ?? null,
        participants: destination.users,
      });
      await sendToChannel({
        channelId: id,
        content,
        mentions,
        attachments,
        navigate: {
          navigate: true,
          mergeHistory: true,
          referredFrom: 'launcher',
        },
      });
    } else {
      await sendToUsers({
        users: destination.users,
        content,
        mentions,
        attachments,
        navigate: {
          navigate: true,
          mergeHistory: true,
          referredFrom: 'launcher',
        },
      });
    }
  }

  const placeholder = createMemo(() => {
    const name = channelName() || (selectedChannel() && previewName());
    return name
      ? t('channelsUi.sendMessageTo', { name })
      : t('channelsUi.sendMessage');
  });

  return (
    <>
      <SplitHeaderLeft>
        <StaticSplitLabel
          class="ph-no-capture"
          label={channelName() || previewName()}
          iconType="channel"
          badges={[
            <SplitHeaderBadge
              text={t('channelsUi.draftBadge')}
              tooltip={t('channelsUi.draftBadgeHint')}
            />,
          ]}
        />
      </SplitHeaderLeft>
      <SplitToolbarLeft>
        <div class="h-full items-center flex" p-1></div>
      </SplitToolbarLeft>
      <div class="relative flex flex-col size-full panel">
        <div class="pt-2 touch:pt-[calc(var(--mobile-content-inset-top)+.5rem)] size-full grow overflow-y-auto @min-[40rem]:px-4">
          <div class="macro-message-width macro-message-padding mx-auto pb-1 h-full">
            <input
              type="text"
              value={channelName()}
              disabled={selectedRecipients().length < 2}
              placeholder={previewName()}
              class="text-xl font-medium mb-6 mt-12 touch:mt-0 bg-transparent border-none outline-none w-full resize-none appearance-none focus:ring-0"
              style="box-shadow: none;"
              onInput={(e) => {
                if (selectedRecipients().length >= 2) {
                  setChannelName(e.currentTarget.value);
                }
              }}
            />
            <RecipientSelector<'user' | 'contact' | 'agent' | 'channel'>
              options={agentOptions}
              createSource={messageRecipients.createSource}
              selectedOptions={selectedRecipients()}
              setSelectedOptions={messageRecipients.select}
              full={messageRecipients.isFull()}
              placeholder={
                ENABLE_AGENT_DMS
                  ? t('channelsUi.composeTo')
                  : t('channelsUi.composeToPeople')
              }
              triedToSubmit={triedToSubmit}
              focusOnMount
              hideMenuOnEscape
              inviteExternalEmails
            />
            <Show when={invitedEmails().length > 0}>
              <div
                role="status"
                class="mt-3 flex items-start gap-3 rounded-md border border-edge-muted bg-ink/3 p-3 text-xs text-ink-muted"
              >
                <PaperPlaneTiltIcon
                  aria-hidden="true"
                  class="mt-0.5 size-4 shrink-0 text-accent"
                />
                <p class="min-w-0 break-words">
                  <strong class="block font-medium text-ink">
                    {t('channelsUi.inviteNoticeTitle')}
                  </strong>
                  {t('channelsUi.inviteNotice', {
                    emails: invitedEmails().join(', '),
                  })}
                </p>
              </div>
            </Show>
            <div class="mt-6 p-3 flex flex-row items-center border border-edge-muted text-ink-placeholder rounded-md">
              <InfoIcon class="shrink-0 size-8 mr-4 fill-edge" />
              <p class="text-xs">{t('channelsUi.composeHint')}</p>
            </div>
          </div>
        </div>
        <DraftComposer placeholder={placeholder()} onSend={handleSend} />
      </div>
    </>
  );
}
