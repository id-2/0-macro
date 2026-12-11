// Web module of `rox.theme-check` (0.1.1).
import {
  type Dispose,
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@macro-inc/extension-sdk';
import { PreviewController } from './preview-controller';
import manifest from './rox-extension.json';
import { SettingsPage, ThemeCheckPanel } from './views';

export const previewController = new PreviewController();
const disposers: Dispose[] = [];

export function activeListenerCount(): number {
  return disposers.length;
}

export async function saveLastCheckedTheme(
  host: Host,
  themeId: string,
  mode: 'light' | 'dark'
): Promise<void> {
  await host.storage.set('last-checked', { themeId, mode });
}

export async function deleteAllThemeCheckData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}

async function openThemeCheck(host: Host): Promise<void> {
  await host.ui.open('theme-check');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    themeCheckPanel: ThemeCheckPanel as Handler,
    openThemeCheck,
    settingsPage: SettingsPage,
  },
  activate(host) {
    disposers.push(
      host.settings.onChange(() => {
        // Reacts cleanly to threshold/preview changes; cleaned up on deactivate.
      })
    );
  },
  deactivate() {
    previewController.forceRestore();
    while (disposers.length > 0) {
      disposers.pop()?.();
    }
  },
  async diagnose() {
    if (previewController.isActive()) {
      return [{ code: 'preview_active', messageKey: 'diag_preview_stuck' }];
    }
    return [];
  },
});
