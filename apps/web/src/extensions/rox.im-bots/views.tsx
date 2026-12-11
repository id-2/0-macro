// SolidJS UI components for `rox.im-bots` (D25).

import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';
import { isSimulatedPlatform, loadBots, removeBotFromList } from './model';

export interface ReplyCardResult {
  readonly botId: string;
  readonly chatId: string;
  readonly operationId: string;
  readonly status: 'confirmed' | 'uncertain' | 'failed';
  readonly mode: 'simulated' | 'live';
}

export function ReplyCard(props: ChatCardProps<ReplyCardResult>) {
  return (
    <section
      data-testid="im-bots-reply-card"
      aria-label={props.host.ui.t('tool_im_reply_title')}
    >
      <p>
        {props.result.botId} / {props.result.chatId}
      </p>
      <p data-testid="reply-mode">
        {props.result.mode === 'simulated'
          ? props.host.ui.t('state_simulator')
          : props.host.ui.t('state_running')}
      </p>
      <Show when={props.result.status === 'uncertain'}>
        <p role="alert">{props.host.ui.t('error_uncertain')}</p>
      </Show>
    </section>
  );
}

export function BotsSettingsPage(props: ComponentProps) {
  const [bots, { refetch }] = createResource(() => loadBots(props.host));

  const onRemove = async (botId: string) => {
    await removeBotFromList(props.host, botId);
    await refetch();
  };

  return (
    <section
      data-testid="im-bots-settings"
      aria-label={props.host.ui.t('page_title')}
    >
      <h2>{props.host.ui.t('page_title')}</h2>
      <p>{props.host.ui.t('help_sessions')}</p>
      <ul>
        <For each={bots() ?? []}>
          {(bot) => (
            <li>
              <span>{bot.label}</span>
              <span>
                {' '}
                (
                {isSimulatedPlatform(bot.platform)
                  ? props.host.ui.t('state_simulator')
                  : bot.platform}
                ){' '}
              </span>
              <span>[{bot.secretRef}]</span>
              <button
                type="button"
                onClick={async () => {
                  await onRemove(bot.botId);
                }}
              >
                {props.host.ui.t('action_remove')}
              </button>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}
