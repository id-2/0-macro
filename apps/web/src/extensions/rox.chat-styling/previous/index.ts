// Previous release 0.1.0 web module of `rox.chat-styling` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@macro-inc/extension-sdk';
import { stylingController } from '../index';
import { SettingsPage, StylePreviewPanel } from '../views';
import manifest from './rox-extension.json';

async function toggleStyling(host: Host): Promise<void> {
  if (stylingController.isActive()) {
    stylingController.remove();
  } else {
    await host.ui.open('style-preview');
  }
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    stylePreviewPanel: StylePreviewPanel,
    toggleStyling,
    settingsPage: SettingsPage,
  },
  deactivate() {
    stylingController.remove();
  },
  async diagnose() {
    return [];
  },
});
