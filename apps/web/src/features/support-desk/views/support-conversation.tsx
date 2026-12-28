import { t } from '@app/lib/i18n';
import { ChannelLoading } from '@channel/Channel/ChannelLoading';
import { DraftComposer } from '@channel/Input/DraftComposer';
import { ChannelMessage } from '@channel/Message';
import { useGlobalNotificationSource } from '@components/app/GlobalAppState';
import { useUserId } from '@core/context/user';
import type { MessageData } from '@core/messages/types';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { getDisplayName, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import XIcon from '@icon/system/regular/x.svg';
import { queryReadyGate } from '@queries/gate';
import { supportKeys } from '@queries/support/keys';
import {
  markSupportChannelRead,
  supportThreadQueryOptions,
  supportTimelineQueryOptions,
} from '@queries/support/support';
import type { SupportChannel } from '@service-storage/support';
import {
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from '@tanstack/solid-query';
import { Button } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  Match,
  on,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';
import {
  buildSupportRows,
  deliveredIds,
  previewText,
  type SupportThreadRow,
} from '../core/timeline';
import { workspaceHandle } from '../core/workspace-detail';
import {
  createSupportOutbox,
  type OutgoingReply,
} from '../primitives/create-support-outbox';
import {
  useSupportLiveUpdates,
  useSupportViewer,
} from '../primitives/support-access';
import { SupportPeople } from './support-people';

const NEAR_END_PX = 120;

/** The team's or person's name and handle, for whichever header hosts the conversation. */
export function SupportConversationTitle(props: { channel: SupportChannel }) {
  return (
    <div class="ph-no-capture flex min-w-0 items-baseline gap-2">
      <h1 class="truncate text-sm font-semibold">{props.channel.teamName}</h1>
      <Show when={workspaceHandle(props.channel)}>
        {(handle) => (
          <span class="shrink-0 text-xs text-ink-muted">{handle()}</span>
        )}
      </Show>
      {/* On a phone the name needs the room; the composer says who answers. */}
      <span class="shrink-0 text-xs text-ink-muted touch:hidden">
        {t('supportDesk.answeringAs')}
      </span>
    </div>
  );
}

/**
 * One support conversation, answered as support. It reads the same
 * messages its members see, so there is nothing to keep in step.
 */
export function SupportConversation(props: { channel: SupportChannel }) {
  // The hosts key this view by channel, so the id never changes under it.
  const channelId = props.channel.channelId;
  const userId = useUserId();
  const queryClient = useQueryClient();
  const notifications = useGlobalNotificationSource();
  const outbox = createSupportOutbox(channelId);
  const [replyTo, setReplyTo] = createSignal<MessageData>();
  const [viewport, setViewport] = createSignal<HTMLDivElement>();
  const [visible, setVisible] = createSignal(!document.hidden);
  useSupportLiveUpdates(() => channelId);

  const timeline = useInfiniteQuery(() =>
    supportTimelineQueryOptions(userId(), channelId)
  );
  const rows = createMemo(() =>
    queryReadyGate(timeline) ? buildSupportRows(timeline.data.pages) : []
  );
  const outgoing = createMemo(() => {
    const delivered = deliveredIds(rows());
    return outbox
      .replies()
      .filter(
        ({ message, status }) => status !== 'sent' && !delivered.has(message.id)
      );
  });
  const lastId = () => {
    const last = rows().at(-1);
    return last?.replies.at(-1)?.id ?? last?.root.id;
  };

  onMount(() => {
    const update = () => setVisible(!document.hidden);
    document.addEventListener('visibilitychange', update);
    onCleanup(() => document.removeEventListener('visibilitychange', update));
  });

  // Read is what was on screen, so a hidden tab keeps its unread count.
  createEffect(
    on([lastId, visible], ([last, shown]) => {
      if (!last || !shown) return;
      fireAndForget(markRead(), 'support-desk');
    })
  );
  const markRead = async () => {
    await markSupportChannelRead(channelId);
    const unread = notifications
      .notifications()
      .filter(
        ({ entity_id, viewed_at }) => entity_id === channelId && !viewed_at
      );
    if (unread.length > 0) await notifications.bulkMarkAsRead(unread);
    await queryClient.invalidateQueries({
      queryKey: supportKeys.channels(userId() ?? '').queryKey,
    });
  };

  // Follow new messages from the end; never pull a reader back from history.
  let nearEnd = true;
  createEffect(
    on([lastId, () => outgoing().length], () => {
      const el = viewport();
      if (el && nearEnd)
        requestAnimationFrame(() => el.scrollTo({ top: el.scrollHeight }));
    })
  );
  const loadEarlier = async () => {
    const el = viewport();
    const fromEnd = el ? el.scrollHeight - el.scrollTop : 0;
    await timeline.fetchNextPage();
    requestAnimationFrame(() => {
      if (el) el.scrollTop = el.scrollHeight - fromEnd;
    });
  };

  return (
    <div class="flex size-full min-h-0 flex-col touch:pt-(--mobile-content-inset-top) touch:pb-(--mobile-content-inset-bottom)">
      <SupportPeople channelId={channelId} />
      <div
        ref={setViewport}
        class="min-h-0 flex-1 overflow-y-auto py-2"
        onScroll={({ currentTarget: el }) => {
          nearEnd =
            el.scrollHeight - el.scrollTop - el.clientHeight < NEAR_END_PX;
        }}
      >
        <Switch>
          <Match when={timeline.isError && !timeline.data}>
            <div role="alert" class="flex flex-col items-center gap-2 pt-16">
              <p class="text-sm text-ink-muted">
                {t('supportDesk.conversationFailed')}
              </p>
              <Button
                variant="secondary"
                size="sm"
                onClick={() =>
                  fireAndForget(timeline.refetch(), 'support-desk')
                }
              >
                {t('common.retry')}
              </Button>
            </div>
          </Match>
          <Match when={!queryReadyGate(timeline)}>
            <ChannelLoading />
          </Match>
          <Match when={true}>
            <Show when={timeline.hasNextPage}>
              <div class="flex justify-center py-2">
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={timeline.isFetchingNextPage}
                  onClick={() => fireAndForget(loadEarlier(), 'support-desk')}
                >
                  {t('supportDesk.earlier')}
                </Button>
              </div>
            </Show>
            <Show when={rows().length === 0 && outgoing().length === 0}>
              <div class="flex flex-col items-center gap-1 px-4 pt-16 text-center">
                <h2 class="text-sm font-medium text-ink">
                  {t('supportDesk.quiet')}
                </h2>
                <p class="max-w-sm text-xs leading-5 text-balance text-ink-muted">
                  {t('supportDesk.quietHint')}
                </p>
              </div>
            </Show>
            <ol aria-label={t('supportDesk.messages')}>
              <For each={rows()}>
                {(row, index) => (
                  <ThreadRow
                    channelId={channelId}
                    row={row}
                    index={index()}
                    onReply={() => setReplyTo(row.root)}
                  />
                )}
              </For>
            </ol>
            <For each={outgoing()}>
              {(reply) => (
                <OutgoingRow
                  reply={reply}
                  onRetry={() =>
                    fireAndForget(outbox.retry(reply), 'support-desk')
                  }
                  onDiscard={() => outbox.discard(reply.message.id)}
                />
              )}
            </For>
          </Match>
        </Switch>
      </div>
      <Show when={replyTo()}>
        {(root) => (
          <div class="mx-2 flex shrink-0 items-center gap-2 rounded-lg bg-hover px-3 py-1 text-xs text-ink-muted">
            <span class="ph-no-capture min-w-0 flex-1 truncate">
              {t('supportDesk.replyingTo', {
                name: getDisplayName(tryRoxId(root().sender_id)),
              })}
              {`: ${previewText(root().content)}`}
            </span>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={t('supportDesk.cancelReply')}
              onClick={() => setReplyTo(undefined)}
            >
              <XIcon class="size-3" />
            </Button>
          </div>
        )}
      </Show>
      <DraftComposer
        placeholder={t('supportDesk.composer')}
        autofocus={!isTouchDevice()}
        onSend={async (snapshot) => {
          const threadId = replyTo()?.id;
          setReplyTo(undefined);
          nearEnd = true;
          // The reply shows its own progress and failure in the conversation.
          fireAndForget(outbox.send(snapshot, threadId), 'support-desk');
        }}
      />
    </div>
  );
}

function ThreadRow(props: {
  channelId: string;
  row: SupportThreadRow;
  index: number;
  onReply: () => void;
}) {
  const userId = useUserId();
  const viewer = useSupportViewer();
  // Without hover it is always visible, so only questions carry it.
  const answerable = () =>
    !isTouchDevice() || props.row.root.sender_id !== viewer()?.supportUserId;
  const [expanded, setExpanded] = createSignal(false);
  const thread = useQuery(() =>
    supportThreadQueryOptions(
      userId(),
      props.channelId,
      expanded() ? props.row.root.id : undefined
    )
  );
  const replies = () =>
    expanded() && queryReadyGate(thread)
      ? thread.data.replies
      : props.row.replies;

  return (
    <li class="group/row relative">
      <ChannelMessage
        message={props.row.root}
        listMeta={{
          index: props.index,
          isNewMessage: false,
          isFirstNewMessage: false,
          isGroupedWithPrevious: props.row.grouped,
        }}
      />
      <Show when={!props.row.root.deleted_at && answerable()}>
        <Button
          variant="ghost"
          size="sm"
          class="absolute top-1 right-2 bg-panel not-touch:opacity-0 group-hover/row:opacity-100 focus-visible:opacity-100 touch:static touch:ml-12"
          onClick={() => props.onReply()}
        >
          {t('supportDesk.replyInThread')}
        </Button>
      </Show>
      <Show when={props.row.replies.length > 0 || props.row.hiddenReplies > 0}>
        <div class="ml-10 border-l border-edge-muted pl-1">
          <Show when={props.row.hiddenReplies > 0 && !expanded()}>
            <Button variant="ghost" size="sm" onClick={() => setExpanded(true)}>
              {t('supportDesk.moreReplies', {
                count: props.row.hiddenReplies,
              })}
            </Button>
          </Show>
          <Show when={expanded() && thread.isError}>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => fireAndForget(thread.refetch(), 'support-desk')}
            >
              {t('supportDesk.threadFailed')}
            </Button>
          </Show>
          <For each={replies()}>
            {(reply) => <ChannelMessage message={reply} />}
          </For>
        </div>
      </Show>
    </li>
  );
}

/** A reply that is on its way, or that didn't arrive. */
function OutgoingRow(props: {
  reply: OutgoingReply;
  onRetry: () => void;
  onDiscard: () => void;
}) {
  const viewer = useSupportViewer();
  const now = new Date().toISOString();
  const message = (): MessageData => ({
    id: props.reply.message.id,
    content: props.reply.message.content,
    sender_id: viewer()?.supportUserId ?? '',
    created_at: now,
    updated_at: now,
    attachments: [],
    reactions: [],
  });
  const files = () => props.reply.message.attachments?.length ?? 0;
  return (
    <div>
      <div class="opacity-70">
        <ChannelMessage message={message()} />
      </div>
      <div class="ml-12 flex min-h-7 items-center gap-2 text-xs text-ink-muted">
        <Show when={files() > 0}>
          <span>{t('supportDesk.files', { count: files() })}</span>
        </Show>
        <Show
          when={props.reply.status === 'failed'}
          fallback={<span role="status">{t('supportDesk.sending')}</span>}
        >
          <span role="alert" class="text-failure">
            {t('supportDesk.notSent')}
          </span>
          <Button variant="ghost" size="sm" onClick={() => props.onRetry()}>
            {t('common.retry')}
          </Button>
          <Button variant="ghost" size="sm" onClick={() => props.onDiscard()}>
            {t('supportDesk.discard')}
          </Button>
        </Show>
      </div>
    </div>
  );
}
