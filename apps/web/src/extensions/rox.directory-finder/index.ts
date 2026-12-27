import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import {
  isNativeFinderAvailable,
  resetDirectoryFinderState,
  revealPathSafely,
} from './model';
import manifest from './rox-extension.json';
import { DirectoryFinderSettingsPage, FinderPaneActionSlot } from './views';

async function revealInFinderAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const target = objects[0];
  if (!target) return;
  const preferParent = Boolean(host.settings.get('prefer-parent-dir') ?? true);
  const result = await revealPathSafely(target.title || target.id, {
    isFile: target.type === 'file',
    preferParentDir: preferParent,
  });
  host.ui.toast(result.toastKey);
}

async function revealCommand(host: Host): Promise<void> {
  if (!isNativeFinderAvailable()) {
    host.ui.toast('ui_bridge_fallback_toast');
    return;
  }
  host.ui.toast('ui_reveal_dispatched_toast');
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    revealInFinderAction: revealInFinderAction as Handler,
    finderPaneActionSlot: FinderPaneActionSlot as Handler,
    revealCommand,
    settingsPage: DirectoryFinderSettingsPage,
  },
  deactivate() {
    resetDirectoryFinderState();
  },
  async diagnose() {
    if (!isNativeFinderAvailable()) {
      return [
        {
          code: 'bridge_unavailable',
          messageKey: 'ui_bridge_unavailable_detail',
        },
      ];
    }
    return [];
  },
});
