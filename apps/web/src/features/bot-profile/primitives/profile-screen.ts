import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import type { Accessor } from 'solid-js';
import type { BotProfileContextValue } from '../context/bot-profile-context';
import type { BotProfileTab } from '../core/route';
import { createDeletion, createPauseControl } from './lifecycle';

export type ProfileLocation = {
  botId: Accessor<string>;
  tab: Accessor<BotProfileTab>;
  setTab(tab: BotProfileTab): void;
};

/** What the desktop and the touch view share. */
export function createProfileScreen(
  { capabilities, host }: BotProfileContextValue,
  location: ProfileLocation
) {
  const source = capabilities.bot(location.botId);
  const bot = () => source.bot.data()?.bot;
  const pause = createPauseControl(source, (failure) =>
    toast.failure(t(`botProfile.${failure}`))
  );
  const deletion = createDeletion(source, {
    onDeleted: host.onDeleted,
    onFailure: () => toast.failure(t('botProfile.deleteFailed')),
  });

  return {
    location,
    source,
    bot,
    pause,
    deletion,
    /** Names the page, while the bot is loading or gone too. */
    title: () => {
      const deleted = deletion.state();
      if (deleted.phase !== 'none') return deleted.name;
      return bot()?.name ?? t('botProfile.title');
    },
    openChat: () => {
      const current = bot();
      if (current) host.openChat(current);
    },
  };
}

export type ProfileScreen = ReturnType<typeof createProfileScreen>;
