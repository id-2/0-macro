import { ViewSidebar } from '@app/components/view-shell';
import { t } from '@app/lib/i18n';
import { MessageTime } from '@channel/components/MessageTime';
import { getDisplayName, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import type { SupportChannel } from '@service-storage/support';
import { Button, cn, Skeleton } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { previewText } from '../core/timeline';
import {
  useSupportChannels,
  useSupportLiveUpdates,
  useSupportViewer,
} from '../primitives/support-access';

/** An operator's list: one conversation per workspace. */
export function SupportChannelList(props: {
  top?: JSX.Element;
  activeChannelId?: string;
  onOpen: (channel: SupportChannel, event: MouseEvent) => void;
}) {
  const { channels, failed, retry } = useSupportChannels();
  useSupportLiveUpdates();
  const [query, setQuery] = createSignal('');
  const [viewport, setViewport] = createSignal<HTMLDivElement>();
  const visible = createMemo(() => {
    const text = query().trim().toLowerCase();
    return (channels() ?? []).filter(
      ({ teamName, teamHandle }) =>
        !text ||
        teamName.toLowerCase().includes(text) ||
        teamHandle.toLowerCase().includes(text)
    );
  });
  const waiting = () =>
    (channels() ?? []).filter(({ unreadCount }) => unreadCount > 0).length;

  const focusRow = (from: Element | undefined, step: 1 | -1) => {
    const rows = [
      ...(viewport()?.querySelectorAll<HTMLElement>('[data-support-open]') ??
        []),
    ];
    rows[from ? rows.indexOf(from as HTMLElement) + step : 0]?.focus();
  };

  return (
    <div class="flex min-h-0 flex-1 flex-col touch:pt-(--mobile-content-inset-top)">
      {props.top}
      <div
        class="shrink-0 px-(--sidebar-gutter) pt-2 touch:px-(--mobile-chrome-gutter)"
        style={{ '--view-search-height': 'var(--sidebar-row-height)' }}
      >
        <ViewSidebar.Search
          label={t('supportDesk.search')}
          value={query()}
          onValueChange={setQuery}
          focusResults={() => focusRow(undefined, 1)}
          hasResults={() => visible().length > 0}
        />
      </div>
      <Show when={channels()}>
        {(loaded) => (
          <p
            role="status"
            class="shrink-0 px-(--sidebar-gutter) pt-3 pb-1 pl-[calc(var(--sidebar-gutter)+var(--sidebar-item-inset))] text-xs text-ink-extra-muted"
          >
            {t('supportDesk.workspaces', { count: loaded().length })}
            {waiting() > 0 &&
              ` · ${t('supportDesk.waiting', { count: waiting() })}`}
          </p>
        )}
      </Show>
      <div
        ref={setViewport}
        class="scrollbar-hidden min-h-0 flex-1 overflow-y-auto px-(--sidebar-gutter) pb-3 touch:pb-(--mobile-content-inset-bottom)"
        onKeyDown={(event) => {
          if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
          const row = document.activeElement;
          if (!row?.matches('[data-support-open]')) return;
          event.preventDefault();
          focusRow(row, event.key === 'ArrowDown' ? 1 : -1);
        }}
      >
        <Switch>
          <Match when={visible().length > 0}>
            <For each={visible()}>
              {(channel) => (
                <SupportChannelRow
                  channel={channel}
                  active={channel.channelId === props.activeChannelId}
                  onOpen={(event) => props.onOpen(channel, event)}
                />
              )}
            </For>
          </Match>
          <Match when={failed()}>
            <Notice
              title={t('supportDesk.listFailed')}
              description={t('supportDesk.listFailedHint')}
              onRetry={() => fireAndForget(retry(), 'support-desk')}
            />
          </Match>
          <Match when={channels() === undefined}>
            <Skeleton.List
              label={t('supportDesk.loading')}
              variant="entity"
              count={6}
            />
          </Match>
          <Match when={query().trim()}>
            <Notice
              title={t('supportDesk.noMatches')}
              description={t('supportDesk.noMatchesHint')}
            />
          </Match>
          <Match when={true}>
            <Notice
              title={t('supportDesk.empty')}
              description={t('supportDesk.emptyHint')}
            />
          </Match>
        </Switch>
      </div>
    </div>
  );
}

function SupportChannelRow(props: {
  channel: SupportChannel;
  active: boolean;
  onOpen: (event: MouseEvent) => void;
}) {
  const viewer = useSupportViewer();
  const unread = () => props.channel.unreadCount;
  const preview = () => {
    const last = props.channel.lastMessage;
    if (!last) return t('supportDesk.noMessages');
    const author =
      last.senderId === viewer()?.supportUserId
        ? t('supportDesk.you')
        : getDisplayName(tryRoxId(last.senderId));
    const text = previewText(last.content) || t('supportDesk.attachment');
    return author ? `${author}: ${text}` : text;
  };

  return (
    <button
      type="button"
      data-support-open=""
      data-press-surface={props.active ? 'self' : ''}
      aria-current={props.active ? 'page' : undefined}
      onClick={(event) => props.onOpen(event)}
      class={cn(
        'flex min-h-14 w-full min-w-0 flex-col justify-center gap-0.5 rounded-lg px-(--sidebar-item-inset) py-1.5 text-left outline-none touch:min-h-16',
        'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent',
        props.active ? 'bg-active' : 'not-touch:hover:bg-hover'
      )}
    >
      <span class="flex w-full min-w-0 items-baseline gap-2">
        <span
          class={cn(
            'ph-no-capture min-w-0 flex-1 truncate text-sm text-ink',
            unread() > 0 && 'font-semibold'
          )}
        >
          {props.channel.teamName}
        </span>
        <Show when={props.channel.lastMessage}>
          {(last) => (
            <MessageTime
              at={last().createdAt}
              class="shrink-0 text-xs text-ink-extra-muted"
            />
          )}
        </Show>
      </span>
      <span class="flex w-full min-w-0 items-center gap-2">
        <span class="ph-no-capture min-w-0 flex-1 truncate text-xs text-ink-muted">
          {preview()}
        </span>
        <Show when={unread() > 0}>
          <span
            aria-label={t('supportDesk.unread', { count: unread() })}
            class="shrink-0 rounded-full bg-accent px-1.5 text-xs leading-4.5 text-panel tabular-nums"
          >
            {unread() > 99 ? '99+' : unread()}
          </span>
        </Show>
      </span>
    </button>
  );
}

function Notice(props: {
  title: string;
  description: string;
  onRetry?: () => void;
}) {
  return (
    <div
      role={props.onRetry ? 'alert' : undefined}
      class="flex flex-col items-center gap-2 px-4 pt-10 text-center"
    >
      <h2 class="text-sm font-medium text-ink">{props.title}</h2>
      <p class="text-xs leading-5 text-balance text-ink-muted">
        {props.description}
      </p>
      <Show when={props.onRetry}>
        {(retry) => (
          <Button
            variant="secondary"
            size="sm"
            class="mt-2"
            onClick={() => retry()()}
          >
            {t('common.retry')}
          </Button>
        )}
      </Show>
    </div>
  );
}
