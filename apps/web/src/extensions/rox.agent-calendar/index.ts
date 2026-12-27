// Web module entry for `rox.agent-calendar`.

import {
  defineExtension,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk';
import manifest from './rox-extension.json';
import { AgentCalendarPanel } from './views';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    calendarPanel: AgentCalendarPanel,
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
