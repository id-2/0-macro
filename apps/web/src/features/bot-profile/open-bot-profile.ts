import { useSplitLayout } from '@components/app/split-layout/layout';
import { useSettingsState } from '@core/constant/SettingsState';
import { isMobile } from '@core/mobile/isMobile';
import { type BotProfileTab, botProfileContent } from './core/route';

/** Opens a personal bot's profile in place of what the caller's pane shows. */
export function useOpenBotProfile() {
  const { replaceSplit } = useSplitLayout();
  const settings = useSettingsState();

  return (botId: string, tab?: BotProfileTab) => {
    replaceSplit({ content: botProfileContent(botId, tab) });
    // On a phone, settings is a sheet over the page just opened.
    if (isMobile()) settings.closeSettings();
  };
}
