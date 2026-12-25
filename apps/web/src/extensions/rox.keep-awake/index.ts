import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
} from '@rox-one/extension-sdk';
import { getWakeLockManager } from './model';
import manifest from './rox-extension.json';
import { KeepAwakeSettingsPage, KeepAwakeStatusSlot } from './views';

async function toggleKeepAwake(host: Host): Promise<void> {
  const manager = getWakeLockManager();
  const result = await manager.toggle();
  host.ui.toast(result.toastKey);
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    keepAwakeStatusSlot: KeepAwakeStatusSlot as Handler,
    toggleKeepAwake,
    settingsPage: KeepAwakeSettingsPage,
  },
  async deactivate() {
    await getWakeLockManager().destroy();
  },
  async diagnose() {
    if (!getWakeLockManager().isSupported()) {
      return [
        {
          code: 'wake_lock_unsupported',
          messageKey: 'ui_unsupported_detail',
        },
      ];
    }
    return [];
  },
});
