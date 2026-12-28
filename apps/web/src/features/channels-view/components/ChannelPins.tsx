import type { MyBot } from '@app/features/agents-view/core/my-bots';
import { t } from '@app/lib/i18n';
import { type ChannelEntity, Entity } from '@entity';
import { cn } from '@ui';
import type { ParentProps } from 'solid-js';
import { Match, Show, Switch } from 'solid-js';
import { BotAvatar, botLabel } from './rail/bot-avatar';
import { ChannelMentionCount } from './rail/ChannelCountPill';

/**
 * Pinned conversations three across, like iMessage: a short last row
 * centers rather than hugging the left edge. Each child takes a third.
 */
export function ChannelPinGrid(props: ParentProps<{ horizontal?: boolean }>) {
  return (
    <div
      role="group"
      aria-label={t('channelsUi.pinnedConversations')}
      class={cn(
        'flex px-(--mobile-chrome-gutter)',
        props.horizontal
          ? 'scrollbar-hidden gap-3 overflow-x-auto overscroll-x-contain pb-4'
          : 'flex-wrap justify-center gap-y-4 pt-2 pb-5'
      )}
    >
      {props.children}
    </div>
  );
}

type PersonalPin = { bot: MyBot; active: boolean };
export type BotPinForChat = (channelId: string) => PersonalPin | undefined;
export function ChannelPin(props: {
  botPin?: PersonalPin;
  channel: ChannelEntity;
  unread: boolean;
  /** Unread messages that mention the viewer; replaces the unread dot. */
  mentions?: number;
  /** The size of the bots' circles in the strip above this row. */
  compact?: boolean;
  onActivate: (event: MouseEvent) => void;
}) {
  return (
    // The tile around the pin is its touch press surface (rowPress.ts).
    <div data-soup-entity data-press-surface class="rounded-xl py-1">
      <button
        type="button"
        aria-current={props.botPin?.active ? 'page' : undefined}
        class={cn(
          'flex w-full min-w-0 flex-col items-center rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-accent',
          props.compact ? 'gap-1.5' : 'gap-2'
        )}
        onClick={(event) => props.onActivate(event)}
      >
        <span
          class={cn(
            'relative shrink-0 rounded-full',
            props.compact ? 'size-14' : 'size-22',
            props.botPin?.active &&
              'ring-2 ring-accent ring-offset-2 ring-offset-panel'
          )}
        >
          <Show
            when={props.botPin}
            fallback={
              <span
                class={cn(
                  'grid size-full place-items-center overflow-hidden rounded-full bg-surface-2 text-ink-muted [&_img]:size-full [&_img]:object-cover',
                  props.compact ? '[&_svg]:size-6' : '[&_svg]:size-9'
                )}
              >
                <Entity.Icon
                  entity={props.channel}
                  suppressClick
                  showTooltip={false}
                />
              </span>
            }
          >
            {(pin) => <BotAvatar bot={pin().bot} />}
          </Show>
          <Switch>
            <Match when={(props.mentions ?? 0) > 0}>
              {/* A one-digit count is a 20px circle centered on the dot's center. */}
              <ChannelMentionCount
                count={props.mentions ?? 0}
                class="absolute top-px left-px h-5 min-w-5 border-2 border-panel"
              />
            </Match>
            <Match when={props.unread}>
              <span
                aria-label={t('channelsUi.unread')}
                class="absolute top-1 left-1 size-3.5 rounded-full border-2 border-panel bg-accent"
              />
            </Match>
          </Switch>
        </span>
        <span
          class={cn(
            'max-w-full truncate text-xs',
            !props.compact && 'px-1',
            props.unread || (props.mentions ?? 0) > 0
              ? 'text-ink'
              : 'text-ink-muted'
          )}
        >
          <Show when={props.botPin} fallback={props.channel.name}>
            {(pin) => (
              <>
                <span aria-hidden="true">{pin().bot.name}</span>
                <span class="sr-only">{botLabel(pin().bot)}</span>
              </>
            )}
          </Show>
        </span>
      </button>
    </div>
  );
}
