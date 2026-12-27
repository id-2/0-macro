// Web module entry for `rox.agent-checklists`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { ChecklistFooterSlot, ChecklistsPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    checklistsPanel: ChecklistsPanel,
    checklistFooter: ChecklistFooterSlot,
  },
  activate() {},
  deactivate() {},
  async diagnose(host: Host) {
    if (!host.permissions.has('messages.read')) {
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
