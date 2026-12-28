import type {
  MyBot,
  MyBotsState,
} from '@app/features/agents-view/core/my-bots';
import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { fireAndForget } from '@core/util/fireAndForget';
import { Key } from '@solid-primitives/keyed';
import { Button, cn, Tooltip } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createMemo, Match, Show, Switch } from 'solid-js';
import { useChannelsView } from '../../channels-view-context';
import { unlistedBotPins } from '../../core/bot-pins';
import { useMyBots, useOpenBotChat } from '../../primitives/my-bots';
import { BotAvatar, botLabel } from './bot-avatar';

type BotPinsProps = {
  bots: readonly MyBot[];
  state: MyBotsState;
  /** The bot whose chat is on screen. */
  activeBotId?: string;
  /** Larger circles with the name under each. */
  phone?: boolean;
  onOpen: (bot: MyBot) => void;
  onRetry: () => void;
};

function BotPin(props: {
  bot: MyBot;
  active: boolean;
  phone?: boolean;
  onOpen: () => void;
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger
        as="button"
        type="button"
        aria-label={botLabel(props.bot)}
        aria-current={props.active ? 'page' : undefined}
        data-bot-pin={props.bot.id}
        class="flex shrink-0 flex-col items-center gap-1.5 rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-accent"
        onClick={() => props.onOpen()}
      >
        <span
          class={cn(
            'block rounded-full',
            props.phone ? 'size-14' : 'size-9',
            props.active && 'ring-2 ring-accent ring-offset-2 ring-offset-panel'
          )}
        >
          <BotAvatar bot={props.bot} />
        </span>
        <Show when={props.phone || props.bot.isDefault}>
          <span class="max-w-24 truncate text-center text-xs text-ink-muted">
            {props.bot.name}
          </span>
        </Show>
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content>{botLabel(props.bot)}</Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** The viewer's bots as a row of circles that scrolls sideways when full. */
function BotPins(props: BotPinsProps) {
  const waiting = () => props.state === 'loading' || props.state === 'creating';

  return (
    <Show when={props.state !== 'empty'}>
      <nav
        aria-label={t('myBots.title')}
        aria-busy={waiting()}
        class={cn(
          'scrollbar-hidden flex shrink-0 overflow-x-auto overscroll-x-contain',
          props.phone
            ? 'gap-3 px-(--mobile-chrome-gutter) pt-2 pb-4'
            : 'gap-2.5 px-(--sidebar-gutter) py-1.5'
        )}
      >
        <Switch>
          <Match when={waiting()}>
            <Skeleton.Root
              label={
                props.state === 'creating'
                  ? t('myBots.creating')
                  : t('myBots.loading')
              }
              class="flex items-center gap-2.5"
            >
              <Skeleton.Circle class={props.phone ? 'size-14' : 'size-9'} />
              <Show when={props.state === 'creating'}>
                <span class="text-xs text-ink-muted" aria-hidden="true">
                  {t('myBots.creating')}
                </span>
              </Show>
            </Skeleton.Root>
          </Match>
          <Match when={props.state === 'failed'}>
            <span class="flex items-center gap-2 text-xs text-ink-muted">
              {t('myBots.loadFailed')}
              <Button variant="ghost" size="sm" onClick={props.onRetry}>
                {t('common.retry')}
              </Button>
            </span>
          </Match>
          <Match when={props.state === 'list'}>
            <Key each={props.bots} by="id">
              {(bot) => (
                <BotPin
                  bot={bot()}
                  active={bot().id === props.activeBotId}
                  phone={props.phone}
                  onOpen={() => props.onOpen(bot())}
                />
              )}
            </Key>
          </Match>
        </Switch>
      </nav>
    </Show>
  );
}

/** The bots pinned above the chat list; a circle opens that bot's chat. */
function BotPinStrip(props: {
  pinned?: ReadonlySet<string>;
  /** The conversation on screen. */
  activeChannelId?: string;
  phone?: boolean;
  onOpenChannel: (channelId: string) => void;
}) {
  const mine = useMyBots();
  const visible = createMemo(() =>
    unlistedBotPins(mine.bots(), mine.chatId, props.pinned)
  );
  const open = useOpenBotChat(mine.chatId, (id) => props.onOpenChannel(id));
  const activeBotId = () => {
    const active = props.activeChannelId;
    if (!active) return undefined;
    return mine.bots().find((bot) => mine.chatId(bot.id) === active)?.id;
  };

  return (
    <BotPins
      bots={visible()}
      state={
        mine.state() === 'list' && visible().length === 0
          ? 'empty'
          : mine.state()
      }
      activeBotId={activeBotId()}
      phone={props.phone}
      onOpen={(bot) => fireAndForget(open(bot), 'channels-view.bot-chat')}
      onRetry={() => fireAndForget(mine.retry(), 'channels-view.my-bots')}
    />
  );
}

/** The strip in the desktop sidebar: a chat opens beside it. */
export function RailBotStrip() {
  const { selectedChannel, setSelectedChannel } = useChannelsView();
  return (
    <BotPinStrip
      activeChannelId={selectedChannel()?.id}
      onOpenChannel={(id) =>
        setSelectedChannel({ type: 'channel', id }, { focusComposer: true })
      }
    />
  );
}

/**
 * The strip above the touch chat list. A phone opens a chat on its own page, a
 * wide touch pane beside the list.
 */
export function TouchBotStrip(props: { pinned: ReadonlySet<string> }) {
  const { mobileLayout, selectedChannel, setSelectedChannel } =
    useChannelsView();
  const layout = useSplitLayout();
  const openChannel = (id: string) => {
    if (mobileLayout()) {
      layout.openWithSplit(
        { type: 'channel', id },
        { referredFrom: 'channels' }
      );
      return;
    }
    setSelectedChannel({ type: 'channel', id });
  };

  return (
    <BotPinStrip
      phone
      pinned={props.pinned}
      activeChannelId={selectedChannel()?.id}
      onOpenChannel={openChannel}
    />
  );
}

/** Known personal DM ids, default first. No provisioning from this observer. */
export function useBotChatPins(): () => ReadonlyMap<string, MyBot> {
  const mine = useMyBots('read-only');
  return createMemo(() => {
    const pins = new Map<string, MyBot>();
    for (const bot of mine.bots()) {
      const id = mine.chatId(bot.id);
      if (id) pins.set(id, bot);
    }
    return pins;
  });
}
