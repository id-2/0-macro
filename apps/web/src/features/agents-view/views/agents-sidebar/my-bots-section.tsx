import { CollapsibleSection, ViewSidebar } from '@app/components/view-shell';
import { useOpenBotProfile } from '@app/features/bot-profile/open-bot-profile';
import {
  BotAvatar,
  botLabel,
} from '@app/features/channels-view/components/rail/bot-avatar';
import {
  useMyBots,
  useOpenBotChat,
} from '@app/features/channels-view/primitives/my-bots';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, pressHandlers } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createMemo, createSignal, Match, Show, Switch } from 'solid-js';
import { type MyBot, matchBots } from '../../core/my-bots';

function BotRow(props: {
  bot: MyBot;
  active: boolean;
  onOpen: () => void;
  /** Absent for an agent that has no profile. */
  onOpenProfile?: () => void;
}) {
  return (
    <ViewSidebar.Item
      as="div"
      active={props.active}
      class="relative h-[58px] items-center gap-3 py-2 text-ink touch:h-16"
      data-my-bot={props.bot.id}
    >
      <button
        type="button"
        class="absolute inset-0 rounded-lg outline-none focus-visible:outline-2 focus-visible:outline-accent"
        aria-label={botLabel(props.bot)}
        aria-current={props.active ? 'page' : undefined}
        {...pressHandlers(() => props.onOpen())}
      />
      <span class="pointer-events-none relative block size-[42px] shrink-0">
        <BotAvatar bot={props.bot} />
      </span>
      <span class="pointer-events-none relative flex min-w-0 flex-1 flex-col gap-1">
        <span class="min-w-0 truncate text-[15px] leading-5 font-medium text-ink">
          {props.bot.name}
        </span>
        <span class="min-w-0 truncate text-[13.5px] leading-[18px] text-ink-muted">
          {props.bot.paused ? t('myBots.paused') : `@${props.bot.handle}`}
        </span>
      </span>
      <Show when={props.onOpenProfile}>
        {(openProfile) => (
          <Button
            variant="ghost"
            size="icon-sm"
            class="relative shrink-0"
            aria-label={t('botProfile.open', { name: props.bot.name })}
            onClick={() => openProfile()()}
          >
            <SlidersIcon class="size-4 touch:size-6 shrink-0 pointer-events-none" />
          </Button>
        )}
      </Show>
    </ViewSidebar.Item>
  );
}

function BotSkeleton(props: { creating: boolean }) {
  return (
    <Skeleton.Root
      label={props.creating ? t('myBots.creating') : t('myBots.loading')}
      class="shrink-0"
    >
      <span class="flex h-[58px] min-w-0 items-center gap-3 px-(--sidebar-item-inset) touch:h-16">
        <Skeleton.Circle class="size-[42px]" />
        <Show
          when={props.creating}
          fallback={<Skeleton.Line size="sm" width="2/5" />}
        >
          <span class="truncate text-sm text-ink-muted" aria-hidden="true">
            {t('myBots.creating')}
          </span>
        </Show>
      </span>
    </Skeleton.Root>
  );
}

function BotGroup(props: {
  title: string;
  bots: readonly MyBot[];
  busy?: boolean;
  isActive: (bot: MyBot) => boolean;
  onOpen: (bot: MyBot) => void;
  /** Absent for agents that have no profile. */
  onOpenProfile?: (bot: MyBot) => void;
  /** Shown in place of the rows: loading, being created, or failed. */
  status?: 'loading' | 'creating' | 'failed';
  onRetry?: () => void;
}) {
  const [open, setOpen] = createSignal(true);
  return (
    <CollapsibleSection.Root
      open={open()}
      onOpenChange={setOpen}
      class="flex shrink-0 flex-col"
    >
      <CollapsibleSection.Header>
        <CollapsibleSection.Trigger class="flex-1">
          <span>{props.title}</span>
          <Show when={!props.status}>
            <span class="text-ink-extra-muted tabular-nums">
              {new Intl.NumberFormat(formatLocale()).format(props.bots.length)}
            </span>
          </Show>
          <CollapsibleSection.Indicator />
        </CollapsibleSection.Trigger>
      </CollapsibleSection.Header>
      <CollapsibleSection.Content class="flex flex-col gap-(--sidebar-row-gap)">
        <ViewSidebar.Nav aria-label={props.title} aria-busy={props.busy}>
          <Switch
            fallback={
              <Key each={props.bots} by="id">
                {(bot) => (
                  <BotRow
                    bot={bot()}
                    active={props.isActive(bot())}
                    onOpen={() => props.onOpen(bot())}
                    onOpenProfile={
                      props.onOpenProfile &&
                      (() => props.onOpenProfile?.(bot()))
                    }
                  />
                )}
              </Key>
            }
          >
            <Match
              when={props.status === 'loading' || props.status === 'creating'}
            >
              <BotSkeleton creating={props.status === 'creating'} />
            </Match>
            <Match when={props.status === 'failed'}>
              <div class="flex items-center gap-2 px-(--sidebar-item-inset) py-2 text-xs text-ink-muted">
                <span class="min-w-0 flex-1">{t('myBots.loadFailed')}</span>
                <Button variant="ghost" size="sm" onClick={props.onRetry}>
                  {t('common.retry')}
                </Button>
              </div>
            </Match>
          </Switch>
        </ViewSidebar.Nav>
      </CollapsibleSection.Content>
    </CollapsibleSection.Root>
  );
}

/**
 * The viewer's own bots at the top of the Agents workspace, and below them
 * their private agents that run outside Rox. A row opens the chat with it, and
 * a bot's button its profile.
 */
export function MyBotsSection(props: {
  search: string;
  /** The chat on screen, whose bot's row reads as selected. */
  activeChannelId?: string;
  onOpenChannel: (channelId: string) => void;
}) {
  const mine = useMyBots();
  const open = useOpenBotChat(mine.chatId, (id) => props.onOpenChannel(id));
  const openProfile = useOpenBotProfile();
  const bots = createMemo(() => matchBots(mine.bots(), props.search));
  const external = createMemo(() =>
    matchBots(mine.externalAgents(), props.search)
  );
  const status = () => {
    const state = mine.state();
    return state === 'list' || state === 'empty' ? undefined : state;
  };
  // A search shows only what it finds.
  const showsBots = () =>
    bots().length > 0 || (!props.search.trim() && !!status());
  const isActive = (bot: MyBot) =>
    !!props.activeChannelId && mine.chatId(bot.id) === props.activeChannelId;
  const openBot = (bot: MyBot) =>
    fireAndForget(open(bot), 'agents-view.bot-chat');

  return (
    <>
      <Show when={showsBots()}>
        <BotGroup
          title={t('myBots.title')}
          bots={bots()}
          status={status()}
          busy={status() === 'loading' || status() === 'creating'}
          isActive={isActive}
          onOpen={openBot}
          onOpenProfile={(bot) => openProfile(bot.id)}
          onRetry={() => fireAndForget(mine.retry(), 'agents-view.my-bots')}
        />
      </Show>
      <Show when={external().length > 0}>
        <BotGroup
          title={t('myBots.external')}
          bots={external()}
          isActive={isActive}
          onOpen={openBot}
        />
      </Show>
    </>
  );
}
