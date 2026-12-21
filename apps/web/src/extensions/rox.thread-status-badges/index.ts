// Web module entry for `rox.thread-status-badges`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import {
  HeaderStatusBadgeSlot,
  RowStatusBadgeSlot,
  ThreadStatusSettingsPage,
} from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    rowStatusBadge: RowStatusBadgeSlot,
    headerStatusBadge: HeaderStatusBadgeSlot,
    settingsPage: ThreadStatusSettingsPage,
  },
  activate() {},
  deactivate() {},
  async diagnose(host: Host) {
    if (!host.permissions.has('sessions.read')) {
      return [
        {
          code: 'permission_revoked',
          messageKey: 'error_permission_denied',
        },
      ];
    }
    return [];
  },
});
