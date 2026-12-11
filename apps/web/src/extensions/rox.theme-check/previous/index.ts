// Previous release 0.1.0 web module of `rox.theme-check` (rollback target).
import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import { previewController } from '../index';
import { SettingsPage, ThemeCheckPanel } from '../views';
import manifest from './rox-extension.json';

async function openThemeCheck(host: Host): Promise<void> {
  await host.ui.open('theme-check');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    themeCheckPanel: ThemeCheckPanel as Handler,
    openThemeCheck,
    settingsPage: SettingsPage,
  },
  deactivate() {
    previewController.forceRestore();
  },
  async diagnose() {
    return previewController.isActive()
      ? [{ code: 'preview_active', messageKey: 'diag_preview_stuck' }]
      : [];
  },
});
