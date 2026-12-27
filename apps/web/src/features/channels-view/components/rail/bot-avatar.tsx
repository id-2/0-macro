import { PersonaAvatar } from '@app/features/agent-dms/components/persona-avatar';
import type { MyBot } from '@app/features/agents-view/core/my-bots';
import { t } from '@app/lib/i18n';
import PauseIcon from '@icon/system/regular/pause.svg';
import { cn } from '@ui';
import { Show } from 'solid-js';

/** What a bot's control is called: its name, and that it is paused. */
export function botLabel(bot: MyBot): string {
  return bot.paused ? t('myBots.pausedName', { name: bot.name }) : bot.name;
}

/** A bot's round picture, filling its parent; a paused bot carries a mark. */
export function BotAvatar(props: { bot: MyBot }) {
  return (
    <span class="relative block size-full" aria-hidden="true">
      <span
        class={cn(
          'block size-full overflow-hidden rounded-full',
          props.bot.paused && 'opacity-60'
        )}
      >
        <PersonaAvatar
          botId={props.bot.id}
          name={props.bot.name}
          avatarUrl={props.bot.avatarUrl}
          size="fill"
        />
      </span>
      <Show when={props.bot.paused}>
        <span
          data-bot-paused=""
          class="absolute -right-0.5 -bottom-0.5 flex size-4 items-center justify-center rounded-full bg-control-raised text-ink ring-2 ring-panel"
        >
          <PauseIcon class="size-2.5" />
        </span>
      </Show>
    </span>
  );
}
