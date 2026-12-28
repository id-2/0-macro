import { t } from '@app/lib/i18n';
import { registerHotkey } from '@core/hotkey/hotkeys';
import { SETTINGS_HUB_ITEMS, type SettingsHubItem } from './hub-config';

/** Digits open the hubs whose numbers the sidebar shows. */
export function registerHubHotkeys(
  scopeId: string,
  openHub: (hub: SettingsHubItem) => void
) {
  for (const hub of SETTINGS_HUB_ITEMS) {
    registerHotkey({
      scopeId,
      hotkey: hub.hotkey,
      description: () => t('settingsNav.goToSection', { section: hub.label }),
      keyDownHandler: () => {
        openHub(hub);
        return true;
      },
    });
  }
}
