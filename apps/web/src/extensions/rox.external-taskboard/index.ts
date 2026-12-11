// Web module of `rox.external-taskboard` 0.1.1 (current release).
// Adapted from `bb-plugin-taskboard` (MIT); notices in `extensions/rox.external-taskboard/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import manifest from './rox-extension.json';
import {
  clearTaskboardListeners,
  ExternalBoardPanel,
  notifyTaskboard,
  TaskboardSettingsPage,
} from './views';

async function linkSource(host: Host, objects: ObjectRef[]): Promise<void> {
  await host.ui.open('external-board', objects[0]);
}

async function refreshBoard(_host: Host): Promise<void> {
  notifyTaskboard();
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    externalBoardPanel: ExternalBoardPanel,
    settingsPage: TaskboardSettingsPage,
    linkSource: linkSource as Handler,
    refreshBoard,
  },
  activate() {},
  deactivate() {
    clearTaskboardListeners();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('tasks.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission_denied',
      });
    }
    if (
      !host.permissions.has('connections.use') ||
      !host.permissions.has('network.connect')
    ) {
      problems.push({
        code: 'AUTH_REQUIRED',
        messageKey: 'error_AUTH_REQUIRED',
      });
    }
    return problems;
  },
});
