// Previous release `0.1.0` web module of `rox.external-taskboard` (rollback target).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  clearTaskboardListeners,
  ExternalBoardPanel,
  notifyTaskboard,
  TaskboardSettingsPage,
} from '../views';
import manifest from './rox-extension.json';

async function linkSource(host: Host, objects: ObjectRef[]): Promise<void> {
  await host.ui.open('external-board', objects[0]);
}

async function refreshBoard(): Promise<void> {
  notifyTaskboard();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    externalBoardPanel: ExternalBoardPanel,
    settingsPage: TaskboardSettingsPage,
    linkSource: linkSource as Handler,
    refreshBoard,
  },
  deactivate() {
    clearTaskboardListeners();
  },
  async diagnose(host: Host) {
    return host.permissions.has('tasks.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
