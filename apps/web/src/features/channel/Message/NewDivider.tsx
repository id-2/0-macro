import { t } from '@app/lib/i18n';
import { useCurrentDay } from '@core/signal/currentDay';
import { formatConversationDay } from '@core/util/time';
import { Show } from 'solid-js';
import { isDateDividerVisible } from './DateDivider';
import type { ChannelMessageListMeta } from './list-meta';
import { MessageFlag } from './MessageFlag';

type NewDividerProps = {
  createdAt: string;
  listMeta?: ChannelMessageListMeta;
  isReply?: boolean;
  onDismiss?: () => void;
};

export function NewDivider(props: NewDividerProps) {
  const currentDay = useCurrentDay();
  const isVisible = () =>
    !props.isReply && props.listMeta?.isFirstNewMessage === true;
  const text = () =>
    isDateDividerVisible(props.createdAt, props.listMeta, props.isReply)
      ? t('channelView.dayWithNew', {
          day: formatConversationDay(props.createdAt, currentDay()),
        })
      : t('channelView.newMessages');

  return (
    <Show when={isVisible()}>
      <button
        type="button"
        class="w-full text-left"
        title={t('channelView.markAsRead')}
        onClick={props.onDismiss}
      >
        <MessageFlag text={text()} highlight />
      </button>
    </Show>
  );
}
