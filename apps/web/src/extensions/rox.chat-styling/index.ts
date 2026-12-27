// Web module of `rox.chat-styling` (0.1.3).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type StyleSlotHandler,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import {
  buildStyleSlotTokens,
  ChatStylingController,
  readChatStylingSettings,
} from './styling';
import { SettingsPage, StylePreviewPanel } from './views';

export const stylingController = new ChatStylingController();
const disposers: Dispose[] = [];

export function activeListenerCount(): number {
  return disposers.length;
}

export async function deleteAllStylingData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

async function toggleStyling(host: Host): Promise<void> {
  if (stylingController.isActive()) {
    stylingController.remove();
  } else {
    await host.ui.open('style-preview');
  }
}

const chatSurfaceStyleSlot: StyleSlotHandler = (host, _context) => {
  return buildStyleSlotTokens(readChatStylingSettings(host));
};

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    stylePreviewPanel: StylePreviewPanel,
    toggleStyling,
    settingsPage: SettingsPage,
    chatSurfaceStyleSlot,
  },
  activate(host) {
    disposers.push(
      host.settings.onChange(() => {
        host.log.info('chat_styling_setting_changed');
        stylingController.refresh(readChatStylingSettings(host));
      })
    );
  },
  deactivate() {
    stylingController.remove();
    while (disposers.length > 0) disposers.pop()?.();
  },
  async diagnose() {
    if (!stylingController.isActive()) {
      return [
        { code: 'variant_unmounted', messageKey: 'diag_variant_unmounted' },
      ];
    }
    return [];
  },
});
